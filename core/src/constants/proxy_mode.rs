use crate::define_code_value_enum;

define_code_value_enum! {
    /// How downloads reach the internet.
    #[derive(Default)]
    pub enum ProxyMode(i32, &'static str) {
        #[default]
        None(0, "No proxy"),
        /// HTTP_PROXY / HTTPS_PROXY / ALL_PROXY / NO_PROXY environment variables.
        System(1, "Use system settings"),
        Http(2, "HTTP proxy"),
        Socks5(3, "SOCKS5 proxy"),
    }
}
