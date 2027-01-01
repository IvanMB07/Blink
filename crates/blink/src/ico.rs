//! Minimal ICO directory reader. Pure logic (no Win32), unit-tested.
//!
//! An `.ico` is a small header plus a directory of images; each image is a
//! DIB or a PNG. We only choose the best entry for a pixel size and hand its
//! bytes to Win32, which decodes it.

pub struct Entry<'a> {
    pub width: u32,
    pub data: &'a [u8],
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// `true` if `new` is a better fit than `cur` for `want`: the smallest image
/// that is at least `want` wide, otherwise the largest available.
fn better(new: u32, cur: u32, want: u32) -> bool {
    match (new >= want, cur >= want) {
        (true, true) => new < cur,
        (true, false) => true,
        (false, true) => false,
        (false, false) => new > cur,
    }
}

/// Picks the best image for `want` pixels. `None` if the data is not a valid
/// icon file or holds no usable image.
pub fn pick(ico: &[u8], want: u32) -> Option<Entry<'_>> {
    if u16_at(ico, 0)? != 0 || u16_at(ico, 2)? != 1 {
        return None;
    }
    let count = u16_at(ico, 4)? as usize;
    let mut best: Option<Entry<'_>> = None;
    for i in 0..count {
        let base = 6 + i * 16;
        let width = match *ico.get(base)? {
            0 => 256,
            n => n as u32,
        };
        let size = u32_at(ico, base + 8)? as usize;
        let off = u32_at(ico, base + 12)? as usize;
        if size == 0 {
            continue;
        }
        let Some(data) = off.checked_add(size).and_then(|end| ico.get(off..end)) else {
            continue;
        };
        let replace = best
            .as_ref()
            .is_none_or(|cur| better(width, cur.width, want));
        if replace {
            best = Some(Entry { width, data });
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds an ICO whose entries are (width byte, payload).
    fn ico(entries: &[(u8, &[u8])]) -> Vec<u8> {
        let mut out = vec![0, 0, 1, 0];
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        let mut off = 6 + entries.len() * 16;
        for (w, data) in entries {
            out.extend_from_slice(&[*w, *w, 0, 0, 1, 0, 32, 0]);
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(off as u32).to_le_bytes());
            off += data.len();
        }
        for (_, data) in entries {
            out.extend_from_slice(data);
        }
        out
    }

    #[test]
    fn picks_smallest_not_smaller_than_wanted() {
        let f = ico(&[(16, b"a"), (32, b"b"), (48, b"c")]);
        assert_eq!(pick(&f, 24).unwrap().data, b"b");
        assert_eq!(pick(&f, 32).unwrap().data, b"b");
        assert_eq!(pick(&f, 1).unwrap().data, b"a");
    }

    #[test]
    fn falls_back_to_largest_when_all_are_smaller() {
        let f = ico(&[(16, b"a"), (32, b"b")]);
        assert_eq!(pick(&f, 64).unwrap().data, b"b");
    }

    #[test]
    fn width_zero_means_256() {
        let f = ico(&[(0, b"big"), (16, b"a")]);
        let e = pick(&f, 200).unwrap();
        assert_eq!((e.width, e.data), (256, &b"big"[..]));
    }

    #[test]
    fn rejects_bad_header_and_skips_out_of_range_entries() {
        assert!(pick(b"", 16).is_none());
        assert!(pick(&[0, 0, 2, 0, 0, 0], 16).is_none());
        let mut f = ico(&[(16, b"a"), (32, b"b")]);
        f.truncate(f.len() - 1); // second image now runs past the end
        assert_eq!(pick(&f, 32).unwrap().data, b"a");
    }
}
