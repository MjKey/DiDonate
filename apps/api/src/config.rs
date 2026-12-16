use std::env;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub listen_addr: String,
    pub database_url: String,
    pub public_origin: String,
    pub twitch_client_id: String,
    pub twitch_client_secret: String,
    pub secure_cookies: bool,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, String> {
        let listen_addr =
            env::var("API_LISTEN_ADDR").unwrap_or_else(|_| "0.0.0.0:3111".to_owned());
        let database_url = env::var("DATABASE_URL")
            .map_err(|_| "DATABASE_URL environment variable is required".to_owned())?;
        let public_origin = env::var("PUBLIC_ORIGIN")
            .unwrap_or_else(|_| "https://di.mjkey.ru".to_owned())
            .trim_end_matches('/')
            .to_owned();
        let twitch_client_id = env::var("TWITCH_CLIENT_ID").unwrap_or_default();
        let twitch_client_secret = env::var("TWITCH_CLIENT_SECRET").unwrap_or_default();
        let secure_cookies = public_origin.starts_with("https://");

        Ok(Self {
            listen_addr,
            database_url,
            public_origin,
            twitch_client_id,
            twitch_client_secret,
            secure_cookies,
        })
    }

    pub fn twitch_redirect_uri(&self) -> String {
        format!("{}/api/v1/auth/twitch/callback", self.public_origin)
    }

    pub fn is_twitch_configured(&self) -> bool {
        !self.twitch_client_id.trim().is_empty() && !self.twitch_client_secret.trim().is_empty()
    }
}
