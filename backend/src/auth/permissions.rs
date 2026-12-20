//! 在架构中的位置：权限码定义（契约第 8 节的权限码清单）。
//! 初学者先看这里：这里为什么不用「直接把权限码写成字符串」？——
//!   因为提取器（extractor）在做校验的时候，手里只有**类型**，拿不到处理器里写的那个字符串。
//!   Rust 的常量泛型只能放数字/布尔/字符，放不了字符串，所以这里用「**标记类型**」的经典写法：
//!   每个权限码定义一个空结构体，处理器里写 `RequirePerm<PermUserList>`，
//!   编译器就能保证「权限码写错」这种错误在编译期就被发现，不会等到运行时才 403。
//! 用到的 API / 关键依赖：`std::marker::PhantomData`（编译期占位，不占运行时空间）。

/// 权限码标记类型的公共接口。
///
/// 做什么：让 `RequirePerm<P>` 能在运行时通过 `P::CODE` 拿到权限码字符串。
/// 为什么 `PhantomData`：结构体里没有任何字段，但我们需要一个类型参数参与，
///   `PhantomData` 就是「我这里有一个类型参数，但不需要真的存它」。
pub trait PermissionCode: Send + Sync + 'static {
    /// 权限码字符串，例如 `system:user:create`。
    const CODE: &'static str;
}

/// 批量生成权限码标记类型。
///
/// 做什么：把「类型名 → 权限码」一次性写清楚，避免到处散落字符串。
/// 为什么用宏：25 个几乎一样的结构体手写太啰嗦，宏生成只要一行一个。
macro_rules! permission_codes {
    ($($name:ident => $code:literal),* $(,)?) => {
        $(
            #[doc = concat!("权限码 `", $code, "`")]
            pub struct $name;

            impl PermissionCode for $name {
                const CODE: &'static str = $code;
            }
        )*
    };
}

permission_codes! {
    // ---- 仪表盘 ----
    PermDashboardView => "dashboard:view",
    // ---- 用户管理 ----
    PermUserList => "system:user:list",
    PermUserCreate => "system:user:create",
    PermUserUpdate => "system:user:update",
    PermUserDelete => "system:user:delete",
    PermUserResetPassword => "system:user:reset-password",
    // ---- 角色管理 ----
    PermRoleList => "system:role:list",
    PermRoleCreate => "system:role:create",
    PermRoleUpdate => "system:role:update",
    PermRoleDelete => "system:role:delete",
    PermRoleAssign => "system:role:assign",
    // ---- 菜单管理 ----
    PermMenuList => "system:menu:list",
    PermMenuCreate => "system:menu:create",
    PermMenuUpdate => "system:menu:update",
    PermMenuDelete => "system:menu:delete",
    // ---- 字典管理 ----
    PermDictList => "system:dict:list",
    PermDictCreate => "system:dict:create",
    PermDictUpdate => "system:dict:update",
    PermDictDelete => "system:dict:delete",
    // ---- 参数配置 ----
    PermConfigList => "system:config:list",
    PermConfigCreate => "system:config:create",
    PermConfigUpdate => "system:config:update",
    PermConfigDelete => "system:config:delete",
    // ---- 操作日志 ----
    PermLogList => "system:log:list",
}
