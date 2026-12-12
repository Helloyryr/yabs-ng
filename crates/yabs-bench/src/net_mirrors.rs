#[derive(Debug, Clone, Copy)]
pub struct RegionalMirror {
    pub region: &'static str,
    pub provider: &'static str,
    pub host: &'static str,
    pub port_min: u16,
    pub port_max: u16,
    pub ipv4: bool,
    pub ipv6: bool,
}

const fn dual_stack(
    region: &'static str,
    provider: &'static str,
    host: &'static str,
    port_min: u16,
    port_max: u16,
) -> RegionalMirror {
    RegionalMirror {
        region,
        provider,
        host,
        port_min,
        port_max,
        ipv4: true,
        ipv6: true,
    }
}

const fn ipv4_only(
    region: &'static str,
    provider: &'static str,
    host: &'static str,
    port_min: u16,
    port_max: u16,
) -> RegionalMirror {
    RegionalMirror {
        ipv6: false,
        ..dual_stack(region, provider, host, port_min, port_max)
    }
}

// Port ranges come from the operators' public speed test catalogs. The
// Eranium range is also documented by upstream YABS. Order is failover order.
// The CLI's offline net-catalog export reads these same pools for CI.
const REGIONAL_POOLS: &[&[RegionalMirror]] = &[
    &[
        dual_stack("EU-West", "Eranium", "iperf-ams-nl.eranium.net", 5201, 5210),
        dual_stack(
            "EU-West",
            "Leaseweb",
            "speedtest.ams1.nl.leaseweb.net",
            5201,
            5210,
        ),
        dual_stack(
            "EU-West",
            "Clouvider",
            "lon.speedtest.clouvider.net",
            5200,
            5209,
        ),
    ],
    &[
        dual_stack(
            "US-East",
            "Leaseweb",
            "speedtest.nyc1.us.leaseweb.net",
            5201,
            5210,
        ),
        // Start at the port confirmed in both directions with eight streams.
        ipv4_only("US-East", "HOSTKEY", "spd-uswb.hostkey.com", 5202, 5209),
        dual_stack(
            "US-East",
            "Clouvider",
            "nyc.speedtest.clouvider.net",
            5200,
            5209,
        ),
    ],
    &[
        dual_stack(
            "AP-East",
            "Leaseweb",
            "speedtest.tyo11.jp.leaseweb.net",
            5201,
            5210,
        ),
        dual_stack(
            "AP-East",
            "Leaseweb",
            "speedtest.sin1.sg.leaseweb.net",
            5201,
            5210,
        ),
        dual_stack(
            "AP-East",
            "Leaseweb",
            "speedtest.hkg12.hk.leaseweb.net",
            5201,
            5210,
        ),
    ],
    &[
        dual_stack(
            "US-West",
            "Leaseweb",
            "speedtest.lax12.us.leaseweb.net",
            5201,
            5210,
        ),
        // The public looking glass documents a single IPv4 iperf3 port.
        ipv4_only("US-West", "SolidNetwork", "lg.lax.netops.me", 5201, 5201),
        dual_stack(
            "US-West",
            "Clouvider",
            "la.speedtest.clouvider.net",
            5200,
            5209,
        ),
    ],
];

pub fn default_regional_mirrors(reduced: bool) -> Vec<Vec<RegionalMirror>> {
    let count = REGIONAL_POOLS.len() - usize::from(reduced);
    REGIONAL_POOLS[..count]
        .iter()
        .map(|pool| pool.to_vec())
        .collect()
}

pub(crate) fn core_regions() -> impl DoubleEndedIterator<Item = &'static str> {
    REGIONAL_POOLS.iter().map(|pool| pool[0].region)
}
