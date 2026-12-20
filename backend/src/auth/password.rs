//! 在架构中的位置：密码的哈希与校验（Argon2id）。
//! 初学者先看这里：**永远不要存明文密码**。正确做法是「单向哈希」：
//!   明文 + 随机盐 → 哈希 → 存哈希；校验时把用户输入的明文用同样的参数再算一次，比对结果。
//!   因为哈希是单向的，数据库泄露了也拿不到用户的真实密码。
//!   Argon2id 是目前推荐的密码哈希算法（抗 GPU 破解能力最强的一档），
//!   `argon2` crate 默认参数就是 Argon2id，输出 PHC 格式字符串：
//!   `$argon2id$v=19$m=19456,t=2,p=1$<盐>$<哈希>`——盐和参数都写在字符串里，
//!   所以以后想升级参数也能正常校验旧密码。
//! 用到的 API / 关键依赖：`argon2`（Argon2 / PasswordHasher / PasswordVerifier）、
//!   `argon2::password_hash::SaltString`。

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;

use crate::error::AppError;

/// 生成密码哈希（PHC 字符串）。
///
/// 做什么：用随机盐 + Argon2id 默认参数计算哈希。
/// 为什么每次都用随机盐：相同的密码如果盐相同，两个用户的哈希值就完全一样，
///   攻击者可以用「彩虹表」批量比对；随机盐让每个用户的哈希都不一样。
pub fn hash_password(password: &str) -> Result<String, AppError> {
    // `OsRng` 是操作系统提供的密码学安全随机数源（不是 `rand::thread_rng`）。
    let salt = SaltString::generate(&mut argon2::password_hash::rand_core::OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| AppError::Internal(format!("密码加密失败：{e}")))?;
    Ok(hash.to_string())
}

/// 校验明文密码与哈希是否匹配。
///
/// 做什么：解析 PHC 字符串（里面带着盐和参数）→ 用同样的参数计算 → 比对。
/// 为什么用 `is_ok()` 而不是解包错误：密码不匹配是**正常业务分支**，不是程序异常。
pub fn verify_password(password: &str, hash: &str) -> bool {
    let parsed = match PasswordHash::new(hash) {
        Ok(parsed) => parsed,
        Err(_) => return false,
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 哈希可以校验通过() {
        let hash = hash_password("admin123456").unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("admin123456", &hash));
        assert!(!verify_password("wrong-password", &hash));
    }

    #[test]
    fn 相同密码两次哈希结果不同_说明盐是随机的() {
        let a = hash_password("same-password").unwrap();
        let b = hash_password("same-password").unwrap();
        assert_ne!(a, b);
        assert!(verify_password("same-password", &a));
        assert!(verify_password("same-password", &b));
    }

    #[test]
    fn 非法哈希字符串不会崩溃() {
        assert!(!verify_password("admin123456", "not-a-hash"));
    }
}
