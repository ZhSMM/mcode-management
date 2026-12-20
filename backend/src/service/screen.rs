//! 在架构中的位置：监控大屏的业务逻辑。
//! 初学者先看这里：本模块把「真实统计」与「模拟指标」拼成一份大屏数据。
//!   - **真实统计**（来自 analytics 数据源的 operation_log 表）：
//!     请求总数、错误率、平均耗时、模块排行、请求方式分布、在线用户数、操作日志；
//!   - **模拟指标**（确定性伪随机生成，用于演示图表）：
//!     趋势曲线、地区分布、告警列表、服务状态、CPU/内存占用。
//!
//!   为什么模拟数据要「确定性」？如果用 `rand::random()`，每次刷新数字都会乱跳，
//!   大屏看起来像在抽风。这里用「时间戳做种子」，保证**同一分钟内多次请求结果一致**，
//!   跨分钟才会变化 —— 既有「活数据」的感觉，又不会闪烁。
//!
//! 用到的 API / 关键依赖：`repository`（数据访问）、`chrono`（时间）。
//!
//! ⚠️ 初学者注意：这个文件里的「造数据」逻辑只服务于演示页面。
//!   真实项目里这些数字应该来自监控采集器（Prometheus / SkyWalking / ELK 等）。

use crate::db::pool::DataSource;
use crate::error::AppError;
use crate::models::common::now_string;
use crate::models::operation_log::OperationLogDto;
use crate::models::screen::{
    AlertItem, DistributionData, RankingData, RegionItem, ScreenOverview, ScreenTotals,
    ServiceItem, TrendData,
};
use crate::repository;
use crate::state::AppState;

/// 趋势图展示多少个时间点（最近 12 小时）。
const TREND_POINTS: usize = 12;

/// 计算平均值用多少条日志。
const AVG_SAMPLE_SIZE: i64 = 200;

/// 大屏底部日志列表展示多少条。
const LOG_LIMIT: i64 = 20;

/// 模拟的告警模板（`{n}` 会被替换成数字）。
const ALERT_TEMPLATES: &[(&str, &str, &str)] = &[
    ("critical", "订单服务响应超过 3 秒", "订单服务"),
    ("warning", "数据库连接池使用率超过 80%", "数据层"),
    ("warning", "缓存命中率下降到 65%", "缓存服务"),
    ("info", "定时任务执行完成，共处理 1284 条", "任务调度"),
    ("critical", "网关 5xx 比例异常升高", "API 网关"),
    ("info", "新增版本 v0.1.0 已发布", "发布系统"),
    ("warning", "磁盘使用率超过 75%", "存储服务"),
    ("info", "自动扩容完成，新增 2 个实例", "弹性伸缩"),
];

/// 模拟的服务清单。
const SERVICE_NAMES: &[&str] = &[
    "用户服务",
    "订单服务",
    "商品服务",
    "支付服务",
    "消息服务",
    "API 网关",
];

/// 模拟的地区清单。
const REGION_NAMES: &[&str] = &["华东", "华北", "华南", "西南", "海外"];

/// 确定性伪随机数生成器（xorshift64）。
///
/// 做什么：给定一个种子，返回一个稳定的伪随机 `u64`。
/// 为什么不用 `rand` 库：① 不想为了一个演示页多引一个依赖；
///   ② 更重要的是它**可复现** —— 同一个种子永远得到同一个数。
fn pseudo_random(seed: u64) -> u64 {
    let mut x = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51afd7ed558ccd);
    x ^= x >> 33;
    x
}

/// 在 `[min, max]` 区间内取一个伪随机数。
///
/// 做什么：`min + 伪随机 % (max - min + 1)`。
/// 为什么这样写：取模会把结果均匀地铺满整个区间，实现「看起来随机但可复现」。
fn bounded(seed: u64, min: i64, max: i64) -> i64 {
    if max <= min {
        return min;
    }
    min + (pseudo_random(seed) % ((max - min + 1) as u64)) as i64
}

/// 生成一个带小数的伪随机百分比（保留 1 位小数）。
fn bounded_percent(seed: u64, min: f64, max: f64) -> f64 {
    let value = bounded(seed, (min * 10.0) as i64, (max * 10.0) as i64) as f64;
    (value / 10.0).round() * 10.0 / 10.0
}

/// 组装大屏数据。
///
/// 做什么：真实统计 + 模拟指标，一次性返回给前端。
/// 为什么要有 `if let Some(analytics)`：万一用户没配置 analytics 数据源，
///   大屏也要能正常显示（只是真实数据为 0），不能直接崩掉。
pub async fn overview(state: &AppState) -> Result<ScreenOverview, AppError> {
    let primary: &DataSource = state.registry.primary();

    // ---- 真实数据（来自 analytics 数据源）----
    let mut total_requests = 0i64;
    let mut failed_requests = 0i64;
    let mut online_users = 0i64;
    let mut avg_response_ms = 0i64;
    let mut ranking = RankingData {
        names: Vec::new(),
        values: Vec::new(),
    };
    let mut distribution = DistributionData {
        names: Vec::new(),
        values: Vec::new(),
    };
    let mut logs: Vec<OperationLogDto> = Vec::new();

    if let Some(analytics) = state.registry.get("analytics") {
        total_requests = repository::screen::count_total_logs(analytics).await?;
        failed_requests = repository::screen::count_failed_logs(analytics).await?;
        online_users = repository::screen::count_distinct_users(analytics).await?;

        // 平均耗时：取最近一批在 Rust 里算（跨引擎兼容，见 repository/screen.rs 注释）
        let durations = repository::screen::recent_durations(analytics, AVG_SAMPLE_SIZE).await?;
        if !durations.is_empty() {
            let sum: i64 = durations.iter().sum();
            avg_response_ms = sum / durations.len() as i64;
        }

        // 模块排行：真实数据优先，不足 6 条时用模拟数据补齐（图表好看一点）
        let modules = repository::screen::top_modules(analytics, 6).await?;
        for (name, value) in modules {
            ranking.names.push(name);
            ranking.values.push(value);
        }
        if ranking.names.len() < 6 {
            let base = time_seed();
            for (index, name) in ["报表服务", "消息推送", "文件上传", "搜索服务", "定时任务"]
                .iter()
                .enumerate()
            {
                if ranking.names.len() >= 6 {
                    break;
                }
                ranking.names.push((*name).to_string());
                ranking
                    .values
                    .push(bounded(base.wrapping_add(index as u64 * 17), 10, 120));
            }
        }

        // 请求方式分布（真实）
        for (method, count) in repository::screen::method_distribution(analytics).await? {
            distribution.names.push(method);
            distribution.values.push(count);
        }
        if distribution.names.is_empty() {
            distribution.names = vec!["GET".into(), "POST".into(), "PUT".into(), "DELETE".into()];
            distribution.values = vec![120, 60, 30, 12];
        }

        // 最近操作日志（真实）
        for row in
            repository::operation_log::list_recent_operation_logs(analytics, LOG_LIMIT).await?
        {
            logs.push(OperationLogDto {
                id: row.id,
                username: row.username,
                module: row.module,
                action: row.action,
                method: row.method,
                path: row.path,
                ip: row.ip,
                params: row.params,
                success: row.success,
                duration_ms: row.duration_ms,
                created_at: row.created_at,
            });
        }
    }

    // ---- 模拟指标 ----
    let seed = time_seed();
    let totals = ScreenTotals {
        online_users,
        total_requests,
        error_rate: if total_requests > 0 {
            ((failed_requests as f64 / total_requests as f64) * 100.0 * 10.0).round() / 10.0
        } else {
            0.0
        },
        avg_response_ms,
        cpu_usage: bounded_percent(seed.wrapping_add(1), 15.0, 85.0),
        memory_usage: bounded_percent(seed.wrapping_add(2), 30.0, 90.0),
        uptime_hours: 24 + bounded(seed.wrapping_add(3), 0, 800),
    };

    let trend = build_trend(seed);
    let regions = build_regions(seed);
    let alerts = build_alerts(seed);
    let services = build_services(seed);

    // 主库里的用户总数也算一个真实指标（顶部卡片用）
    let user_count =
        repository::user::count_users(primary, &crate::models::user::UserQuery::default()).await?;

    Ok(ScreenOverview {
        updated_at: now_string(),
        totals: ScreenTotals {
            online_users: totals.online_users.max(user_count.min(99)),
            ..totals
        },
        trend,
        ranking,
        distribution,
        regions,
        alerts,
        services,
        logs,
    })
}

/// 时间种子：按「分钟」取种子。
///
/// 做什么：返回当前时间戳除以 60 的结果。
/// 为什么按分钟：同一分钟内刷新大屏，数字保持不变（不闪烁）；跨分钟才更新。
fn time_seed() -> u64 {
    (chrono::Local::now().timestamp() / 60) as u64
}

/// 生成最近 12 小时的访问趋势。
fn build_trend(seed: u64) -> TrendData {
    let now = chrono::Local::now();
    let mut labels = Vec::with_capacity(TREND_POINTS);
    let mut visits = Vec::with_capacity(TREND_POINTS);
    let mut errors = Vec::with_capacity(TREND_POINTS);

    for index in 0..TREND_POINTS {
        // 从最早的点到最新的点，依次向前推 1 小时
        let point = now - chrono::Duration::hours((TREND_POINTS - 1 - index) as i64);
        labels.push(point.format("%H:00").to_string());

        let base = seed.wrapping_add(index as u64 * 31);
        visits.push(bounded(base, 120, 980));
        errors.push(bounded(base.wrapping_add(7), 0, 60));
    }

    TrendData {
        labels,
        visits,
        errors,
    }
}

/// 生成地区分布数据。
fn build_regions(seed: u64) -> Vec<RegionItem> {
    let mut items = Vec::with_capacity(REGION_NAMES.len());
    let total: i64 = REGION_NAMES
        .iter()
        .enumerate()
        .map(|(index, _)| bounded(seed.wrapping_add(index as u64 * 53), 80, 900))
        .sum();

    for (index, name) in REGION_NAMES.iter().enumerate() {
        let value = bounded(seed.wrapping_add(index as u64 * 53), 80, 900);
        let rate = if total > 0 {
            ((value as f64 / total as f64) * 100.0 * 10.0).round() / 10.0
        } else {
            0.0
        };
        items.push(RegionItem {
            name: (*name).to_string(),
            value,
            rate,
        });
    }
    items
}

/// 生成告警列表。
fn build_alerts(seed: u64) -> Vec<AlertItem> {
    let now = chrono::Local::now();
    ALERT_TEMPLATES
        .iter()
        .enumerate()
        .map(|(index, (level, title, source))| {
            let minutes_ago = bounded(seed.wrapping_add(index as u64 * 11), 1, 90);
            AlertItem {
                id: index as i64 + 1,
                level: (*level).to_string(),
                title: (*title).to_string(),
                source: (*source).to_string(),
                time: (now - chrono::Duration::minutes(minutes_ago))
                    .format("%H:%M:%S")
                    .to_string(),
            }
        })
        .collect()
}

/// 生成服务健康状态列表。
fn build_services(seed: u64) -> Vec<ServiceItem> {
    SERVICE_NAMES
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let base = seed.wrapping_add(index as u64 * 29);
            // 用一个数决定状态：0=正常 1=预警 2=故障
            let roll = pseudo_random(base) % 100;
            let status = if roll < 78 {
                "up"
            } else if roll < 93 {
                "warn"
            } else {
                "down"
            };
            ServiceItem {
                name: (*name).to_string(),
                status: status.to_string(),
                qps: bounded(base.wrapping_add(1), 20, 460),
                response_ms: bounded(base.wrapping_add(2), 12, 320),
                uptime: bounded_percent(base.wrapping_add(3), 92.0, 99.99),
            }
        })
        .collect()
}
