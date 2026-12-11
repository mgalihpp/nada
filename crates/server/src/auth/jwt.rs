use api_types::{Role, UserId};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

/// Access-token claims. `sub` is always the user's UUID as a string (the old app used numbers,
/// which broke every protected route on a fresh install).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub role: Role,
    pub exp: i64,
    pub iat: i64,
    pub jti: String,
}

pub struct JwtKeys {
    encoding: EncodingKey,
    decoding: DecodingKey,
    validation: Validation,
    ttl_secs: i64,
}

impl JwtKeys {
    pub fn new(secret: &[u8], ttl_minutes: i64) -> Self {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.leeway = 5;
        Self {
            encoding: EncodingKey::from_secret(secret).expect("HMAC key"),
            decoding: DecodingKey::from_secret(secret).expect("HMAC key"),
            validation,
            ttl_secs: ttl_minutes * 60,
        }
    }

    pub fn ttl_secs(&self) -> u64 {
        self.ttl_secs as u64
    }

    /// The single place claims are built.
    pub fn issue(&self, user: UserId, role: Role) -> String {
        let now = OffsetDateTime::now_utc().unix_timestamp();
        let claims = Claims {
            sub: user.to_string(),
            role,
            iat: now,
            exp: now + self.ttl_secs,
            jti: Uuid::now_v7().to_string(),
        };
        encode(&Header::new(Algorithm::HS256), &claims, &self.encoding).expect("HS256 encoding cannot fail")
    }

    pub fn verify(&self, token: &str) -> Option<(UserId, Role)> {
        let data = decode::<Claims>(token, &self.decoding, &self.validation).ok()?;
        let id = data.claims.sub.parse().ok()?;
        Some((id, data.claims.role))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issues_and_verifies_uuid_subject() {
        let keys = JwtKeys::new(b"0123456789abcdef0123456789abcdef", 15);
        let id = UserId(Uuid::now_v7());
        let token = keys.issue(id, Role::Admin);
        assert_eq!(keys.verify(&token), Some((id, Role::Admin)));
        assert_eq!(JwtKeys::new(b"another-secret-another-secret-xx", 15).verify(&token), None);
        assert_eq!(JwtKeys::new(b"0123456789abcdef0123456789abcdef", -1).verify(&JwtKeys::new(b"0123456789abcdef0123456789abcdef", -1).issue(id, Role::User)), None);
    }
}
