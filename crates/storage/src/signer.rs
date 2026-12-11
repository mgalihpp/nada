use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use time::OffsetDateTime;

type HmacSha256 = Hmac<Sha256>;

pub const AUDIO_TTL_SECS: i64 = 10 * 60;
const IMAGE_BUCKET_SECS: i64 = 24 * 60 * 60;

#[derive(Debug, PartialEq, Eq)]
pub enum SignError {
    Expired,
    BadSignature,
}

/// Signs `/media/{key}?exp=&sig=` with `sig = HMAC-SHA256(key + "\n" + exp)`.
#[derive(Clone)]
pub struct Signer {
    key: Vec<u8>,
    base_url: String,
}

impl Signer {
    pub fn new(secret: &[u8], public_base_url: &str) -> Self {
        Self { key: secret.to_vec(), base_url: public_base_url.trim_end_matches('/').to_owned() }
    }

    fn mac(&self, key: &str, exp: i64) -> Vec<u8> {
        let mut mac = HmacSha256::new_from_slice(&self.key).expect("HMAC accepts any key length");
        mac.update(key.as_bytes());
        mac.update(b"\n");
        mac.update(exp.to_string().as_bytes());
        mac.finalize().into_bytes().to_vec()
    }

    pub fn sign(&self, key: &str, exp: i64) -> String {
        format!("{}/media/{}?exp={exp}&sig={}", self.base_url, key, hex::encode(self.mac(key, exp)))
    }

    pub fn verify_at(&self, key: &str, exp: i64, sig: &str, now: i64) -> Result<(), SignError> {
        let given = hex::decode(sig).map_err(|_| SignError::BadSignature)?;
        let expected = self.mac(key, exp);
        if !bool::from(expected.ct_eq(&given)) {
            return Err(SignError::BadSignature);
        }
        if now > exp {
            return Err(SignError::Expired);
        }
        Ok(())
    }

    pub fn verify(&self, key: &str, exp: i64, sig: &str) -> Result<(), SignError> {
        self.verify_at(key, exp, sig, OffsetDateTime::now_utc().unix_timestamp())
    }
}

impl nada_core::media::UrlSigner for Signer {
    fn audio_url(&self, key: &str) -> (String, OffsetDateTime) {
        let exp = OffsetDateTime::now_utc().unix_timestamp() + AUDIO_TTL_SECS;
        (self.sign(key, exp), OffsetDateTime::from_unix_timestamp(exp).expect("valid timestamp"))
    }

    fn image_url(&self, key: &str) -> String {
        // Expiry rounds up to the end of the next day, so the URL stays identical all day.
        let now = OffsetDateTime::now_utc().unix_timestamp();
        let exp = (now / IMAGE_BUCKET_SECS + 2) * IMAGE_BUCKET_SECS;
        self.sign(key, exp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(url: &str) -> (String, i64, String) {
        let (path, query) = url.split_once('?').unwrap();
        let key = path.split_once("/media/").unwrap().1.to_owned();
        let mut exp = 0;
        let mut sig = String::new();
        for kv in query.split('&') {
            match kv.split_once('=').unwrap() {
                ("exp", v) => exp = v.parse().unwrap(),
                ("sig", v) => sig = v.to_owned(),
                _ => {}
            }
        }
        (key, exp, sig)
    }

    #[test]
    fn valid_signature_passes_until_expiry() {
        let s = Signer::new(b"secret", "http://localhost:3000/");
        let (key, exp, sig) = parts(&s.sign("audio/x/128.m4a", 1000));
        assert_eq!(key, "audio/x/128.m4a");
        assert_eq!(s.verify_at(&key, exp, &sig, 999), Ok(()));
        assert_eq!(s.verify_at(&key, exp, &sig, 1001), Err(SignError::Expired));
    }

    #[test]
    fn tampering_fails() {
        let s = Signer::new(b"secret", "http://x");
        let (key, exp, sig) = parts(&s.sign("audio/x/128.m4a", 1000));
        assert_eq!(s.verify_at("audio/y/128.m4a", exp, &sig, 0), Err(SignError::BadSignature));
        assert_eq!(s.verify_at(&key, exp + 1, &sig, 0), Err(SignError::BadSignature));
        assert_eq!(Signer::new(b"other", "http://x").verify_at(&key, exp, &sig, 0), Err(SignError::BadSignature));
        assert_eq!(s.verify_at(&key, exp, "zz", 0), Err(SignError::BadSignature));
    }
}
