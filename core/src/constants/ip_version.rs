use crate::define_code_value_enum;

define_code_value_enum! {
    /// Which internet protocol downloads use (Options › Advanced).
    #[derive(Default)]
    pub enum IpVersion(i32, &'static str) {
        #[default]
        Auto(0, "IPv4 or IPv6 (automatic)"),
        Ipv4(1, "IPv4 only"),
        Ipv6(2, "IPv6 only"),
    }
}
