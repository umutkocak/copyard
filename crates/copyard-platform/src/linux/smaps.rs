//! Reading `/proc/self/smaps_rollup`.

use crate::memory::Usage;

pub fn usage(rollup: &str) -> Usage {
    let field = |name: &str| {
        let value = rollup.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'));
        value.and_then(kibibytes).unwrap_or(0)
    };
    let private_resident = field("Private_Clean") + field("Private_Dirty");
    Usage { private_resident, private_total: private_resident + field("Swap") }
}

fn kibibytes(value: &str) -> Option<u64> {
    value.trim().strip_suffix("kB")?.trim_end().parse::<u64>().ok()?.checked_mul(1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_private_pages_and_swap() {
        let rollup = "\
55d0c0a5a000-7ffd1f9f5000 ---p 00000000 00:00 0                          [rollup]
Rss:               40960 kB
Pss:               30000 kB
Private_Clean:      1024 kB
Private_Dirty:     20480 kB
Referenced:        40960 kB
Swap:                512 kB
SwapPss:             256 kB
";
        let usage = usage(rollup);
        assert_eq!(usage.private_resident, (1024 + 20480) * 1024);
        assert_eq!(usage.private_total, usage.private_resident + 512 * 1024);
    }

    #[test]
    fn missing_fields_count_as_nothing() {
        assert_eq!(usage(""), Usage::default());
        assert_eq!(usage("Private_Dirty: many kB\nSwap:"), Usage::default());
    }
}
