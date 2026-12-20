//! 在架构中的位置：JWT 的签发与解析。
//! 初学者先看这里：JWT（JSON Web Token）= 「服务端签名的身份证明」。
//!   登录成功后服务端把「用户 id + 账号 + 过期时间」用密钥签名成一个字符串，
//!   前端每次请求都带上它，服务端只验签、不查库就能确认「你是谁」，
//!   大幅减少数据库压力。签名用 HMAC-SHA256（HS256），对称加密：签发和验证用同一把密钥。
//! 用到的 API / 关键依赖：`jsonwebtoken`（encode / decode）、`chrono`（计算过期时间）。
//!
//! 契约对应：CONTRACT.md 第 6 节「认证」。
//!   载荷固定包含 `sub`（用户 id 字符串）、`username`、`iat`、`exp`、`iss`（固定 `mcode-management`）。

use chrono::Utc;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};

use crate::error::AppError;

/// 签发者标识，固定值。校验时必须一致，否则拒绝。
pub const ISSUER: &str = "mcode-management";

/// JWT 载荷。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Claims {
    /// 用户 id（字符串形式，因为 JWT 标准里 `sub` 是字符串）。
    pub sub: String,
    /// 登录账号，方便前端直接显示。
    pub username: String,
    /// 签发时间（Unix 秒）。
    pub iat: i64,
    /// 过期时间（Unix 秒）。
    pub exp: i64,
    /// 签发者。
    pub iss: String,
}

/// 签发 Token。
///
/// 做什么：生成 `iat`/`exp`，用 HS256 签名，返回 `(token, 有效期秒数)`。
/// 为什么用 `SystemTime::now()`：JWT 的时间字段必须是 Unix 秒（UTC），
///   不能用本地时区时间，否则跨时区会算错。
pub fn issue_token(
    secret: &str,
    expires_in: i64,
    user_id: i64,
    username: &str,
) -> Result<(String, i64), AppError> {
    let now = Utc::now().timestamp();
    let claims = Claims {
        sub: user_id.to_string(),
        username: username.to_string(),
        iat: now,
        exp: now + expires_in,
        iss: ISSUER.to_string(),
    };

    let token = encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(format!("签发 Token 失败：{e}")))?;

    Ok((token, expires_in))
}

/// 解析并校验 Token。
///
/// 做什么：验签、检查 `exp` 是否过期、检查 `iss` 是否是本系统。
/// 为什么每项都要校验：只验签不查过期时间的话，一个泄露的 token 可以永久使用；
///   `iss` 校验则防止别的系统用同一把密钥签发的 token 混进来。
pub fn decode_token(secret: &str, token: &str) -> Result<Claims, AppError> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[ISSUER]);
    validation.validate_exp = true;

    decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .map(|data| data.claims)
    .map_err(|e| match e.kind() {
        jsonwebtoken::errors::ErrorKind::ExpiredSignature => {
            AppError::Unauthorized("登录已过期，请重新登录".to_string())
        }
        _ => AppError::Unauthorized("登录凭证无效，请重新登录".to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 签发并解析token() {
        let (token, expires_in) = issue_token("test-secret", 7200, 7, "admin").unwrap();
        assert_eq!(expires_in, 7200);
        let claims = decode_token("test-secret", &token).unwrap();
        assert_eq!(claims.sub, "7");
        assert_eq!(claims.username, "admin");
        assert_eq!(claims.iss, ISSUER);
    }

    #[test]
    fn 密钥错误或token被篡改都会失败() {
        let (token, _) = issue_token("secret-a", 7200, 1, "admin").unwrap();
        assert!(decode_token("secret-b", &token).is_err());
        assert!(decode_token("secret-a", "not-a-token").is_err());
    }
}
