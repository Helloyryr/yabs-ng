#[derive(Debug, Clone)]
pub struct RegionalMirror {
    pub region: &'static str,
    pub provider: &'static str,
    pub host: &'static str,
    pub port_min: u16,
    pub port_max: u16,
}

/// 全球测速区域与同区主/备镜像池（保持地理一致性，避免跨大洲错误 Failover）
pub fn default_regional_mirrors(reduced: bool) -> Vec<Vec<RegionalMirror>> {
    let mut groups = vec![
        vec![
            RegionalMirror {
                region: "EU-West",
                provider: "Clouvider",
                host: "lon.speedtest.clouvider.net",
                port_min: 5200,
                port_max: 5209,
            },
            RegionalMirror {
                region: "EU-West",
                provider: "Eranium",
                host: "iperf-ams-nl.eranium.net",
                port_min: 5201,
                port_max: 5210,
            },
        ],
        vec![
            RegionalMirror {
                region: "US-East",
                provider: "Leaseweb",
                host: "speedtest.nyc1.us.leaseweb.net",
                port_min: 5201,
                port_max: 5210,
            },
            RegionalMirror {
                region: "US-East",
                provider: "Clouvider",
                host: "nyc.speedtest.clouvider.net",
                port_min: 5200,
                port_max: 5209,
            },
        ],
        vec![
            RegionalMirror {
                region: "AP-East",
                provider: "Leaseweb",
                host: "speedtest.sin1.sg.leaseweb.net",
                port_min: 5201,
                port_max: 5210,
            },
            RegionalMirror {
                region: "AP-East",
                provider: "Leaseweb",
                host: "speedtest.hkg12.hk.leaseweb.net",
                port_min: 5201,
                port_max: 5210,
            },
            RegionalMirror {
                region: "AP-East",
                provider: "Leaseweb",
                host: "speedtest.tyo11.jp.leaseweb.net",
                port_min: 5201,
                port_max: 5210,
            },
        ],
    ];

    if !reduced {
        groups.push(vec![
            RegionalMirror {
                region: "US-West",
                provider: "Clouvider",
                host: "la.speedtest.clouvider.net",
                port_min: 5200,
                port_max: 5209,
            },
            RegionalMirror {
                region: "US-West",
                provider: "Leaseweb",
                host: "speedtest.lax11.us.leaseweb.net",
                port_min: 5201,
                port_max: 5210,
            },
        ]);
        groups.push(vec![RegionalMirror {
            region: "SA-BR",
            provider: "Edgoo",
            host: "speedtest.sao1.edgoo.net",
            port_min: 9204,
            port_max: 9240,
        }]);
    }

    groups
}
