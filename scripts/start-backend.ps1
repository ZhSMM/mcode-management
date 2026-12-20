<#
    启动 Rust 后端（开发模式）

    在架构中的位置：
      这是「一键启动」脚本的第 1 步，负责把 Rust 后端跑起来。
      后端真正监听 127.0.0.1:3000，API 前缀是 /api。

    初学者先看这里：
      1. PowerShell 里进入本脚本所在目录的上一级（项目根目录）；
      2. 执行： .\scripts\start-backend.ps1
      3. 第一次运行会自动从 .env.example 复制出 .env（里面是默认配置）；
      4. 看到 "listening on 127.0.0.1:3000" 说明启动成功。

    用到的 API / 关键依赖：
      - cargo run：Rust 的官方构建与运行命令（cargo 类似 npm，只是 Rust 生态的包管理器）。
      - dotenvy：后端启动时读取 .env 里的配置（端口、数据库、JWT 密钥等）。

    常见问题：
      - 提示 "无法加载文件 ... 因为在此系统上禁止运行脚本"：
        先执行一次  Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass
      - 提示端口被占用：修改 backend/.env 里的 APP_PORT，然后同步修改
        frontend/vite.config.ts 里的代理目标端口。
#>

$ErrorActionPreference = 'Stop'

# 用 $PSScriptRoot 定位脚本所在目录，避免「当前工作目录」不同导致找不到项目。
$projectRoot = Split-Path -Parent $PSScriptRoot
$backendDir  = Join-Path $projectRoot 'backend'

if (-not (Test-Path $backendDir)) {
    throw "找不到后端目录：$backendDir"
}

Set-Location $backendDir

# ---- 第一次运行时生成 .env（.env 里可能含密钥，所以不入库）----
if (-not (Test-Path '.env')) {
    if (Test-Path '.env.example') {
        Copy-Item '.env.example' '.env'
        Write-Host '[提示] 已根据 .env.example 生成 .env，请按需修改端口与 JWT_SECRET。' -ForegroundColor Yellow
    } else {
        Write-Host '[提示] 未找到 .env.example，后端将使用代码内置的默认配置启动。' -ForegroundColor Yellow
    }
}

Write-Host '==> 启动 Rust 后端（cargo run，首次会编译依赖，请耐心等待）...' -ForegroundColor Cyan
Write-Host '    接口地址：http://127.0.0.1:3000/api' -ForegroundColor DarkGray

# cargo run 会一直占用当前终端直到按 Ctrl+C 停止服务，这是正常现象。
cargo run
