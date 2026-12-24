//! Terminal sound blips: the only universal terminal feedback is BEL.

use dropet_core::rt::*;

/// How many terminal BELs a batch of sound bits deserves: 3 for a rare hatch or death, 2 for
/// a hatch / evolution / game win / new egg, 1 for ordinary action feedback, 0 for silent
/// bookkeeping (sleep/wake transitions, misses, plain pokes on refused actions).
pub fn sfx_bell_count(bits: u32) -> u8 {
    if bits & (SFX_RARE | SFX_DEATH) != 0 {
        return 3;
    }
    if bits & (SFX_HATCH | SFX_EVOLVE | SFX_WIN | SFX_NEW_EGG) != 0 {
        return 2;
    }
    if bits & (SFX_FEED | SFX_REFUSE | SFX_ANNOY | SFX_WASH | SFX_PLAY | SFX_HIT) != 0 {
        return 1;
    }
    0
}

/// Returns the BEL bytes for a batch of sound bits (empty when muted or silent).
pub fn ring_bells_bytes(bits: u32, enabled: bool) -> Vec<u8> {
    if !enabled {
        return Vec::new();
    }
    vec![0x07u8; sfx_bell_count(bits) as usize]
}

/// Takes the runtime's pending sound bits and returns bytes to write to the terminal.
pub fn take_and_ring(rt: &mut Runtime, enabled: bool) -> Vec<u8> {
    let bits = rt_take_sfx(rt);
    ring_bells_bytes(bits, enabled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bell_counts_by_event_priority() {
        assert_eq!(sfx_bell_count(0), 0);
        assert_eq!(sfx_bell_count(SFX_SLEEP | SFX_WAKE), 0);
        assert_eq!(sfx_bell_count(SFX_POKE), 0);
        assert_eq!(sfx_bell_count(SFX_FEED), 1);
        assert_eq!(sfx_bell_count(SFX_REFUSE | SFX_POKE), 1);
        assert_eq!(sfx_bell_count(SFX_HATCH | SFX_POKE), 2);
        assert_eq!(sfx_bell_count(SFX_EVOLVE), 2);
        assert_eq!(sfx_bell_count(SFX_WIN | SFX_HIT), 2);
        assert_eq!(sfx_bell_count(SFX_HATCH | SFX_RARE | SFX_POKE), 3);
        assert_eq!(sfx_bell_count(SFX_DEATH), 3);
        assert_eq!(ring_bells_bytes(SFX_HATCH, false), Vec::<u8>::new());
        assert_eq!(ring_bells_bytes(SFX_HATCH, true), vec![7, 7]);
    }
}
