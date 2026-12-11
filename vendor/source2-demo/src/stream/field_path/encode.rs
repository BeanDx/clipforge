use crate::entity::field::FieldPath;
use crate::stream::bits::BitsWriter;
use crate::stream::field_path::{FieldOp, FieldPathCodec};
use std::io;

/// Signed difference of one path component, the way the decoder applies it (wrapping u16).
fn delta(prev: &FieldPath, next: &FieldPath, i: usize) -> i32 {
    next.path[i].wrapping_sub(prev.path[i]) as i16 as i32
}

/// Writes the ops that move the decoder from `prev` to `next`.
///
/// Uses the ops the engine itself emits most often where they fit, and the
/// generic non-topological ops otherwise. Paths are expected in ascending order,
/// like the engine sends them, but any pair is encodable.
pub(crate) fn write_field_path(
    codec: &FieldPathCodec,
    w: &mut impl BitsWriter,
    prev: &FieldPath,
    next: &FieldPath,
) -> io::Result<()> {
    let (pl, nl) = (prev.last, next.last);
    let common = pl.min(nl);
    let prefix_same = |upto: usize| (0..upto).all(|i| prev.path[i] == next.path[i]);

    // same depth, only the last component grows
    if pl == nl && prefix_same(nl) {
        let d = delta(prev, next, nl);
        if (1..=4).contains(&d) {
            let op = [FieldOp::PlusOne, FieldOp::PlusTwo, FieldOp::PlusThree, FieldOp::PlusFour][d as usize - 1];
            return codec.write_op(w, op);
        }
        if d >= 5 {
            codec.write_op(w, FieldOp::PlusN)?;
            return w.write_ubit_var_fp(d - 5);
        }
    }

    // one level deeper: grow the current component, push one
    if nl == pl + 1 && prefix_same(pl) {
        let d = delta(prev, next, pl);
        let r = next.path[nl] as i32;
        match (d, r) {
            (0, 0) => return codec.write_op(w, FieldOp::PushOneLeftDeltaZeroRightZero),
            (1, 0) => return codec.write_op(w, FieldOp::PushOneLeftDeltaOneRightZero),
            (1, _) => {
                codec.write_op(w, FieldOp::PushOneLeftDeltaOneRightNonZero)?;
                return w.write_ubit_var_fp(r);
            }
            (d, 0) if d >= 2 => {
                codec.write_op(w, FieldOp::PushOneLeftDeltaNRightZero)?;
                return w.write_ubit_var_fp(d);
            }
            (d, _) if d >= 2 => {
                codec.write_op(w, FieldOp::PushOneLeftDeltaNRightNonZero)?;
                w.write_ubit_var_fp(d - 2)?;
                return w.write_ubit_var_fp(r - 1);
            }
            _ => {}
        }
    }

    // back to the top level
    if nl == 0 && pl > 0 {
        let d = delta(prev, next, 0);
        if d == 1 {
            return codec.write_op(w, FieldOp::PopAllButOnePlusOne);
        }
        if d > 1 {
            codec.write_op(w, FieldOp::PopAllButOnePlusN)?;
            return w.write_ubit_var_fp(d - 1);
        }
    }

    if nl > pl {
        // adjust every existing component (by delta - 1), then push the rest
        codec.write_op(w, FieldOp::PushNAndNonTopological)?;
        for i in 0..=pl {
            let d = delta(prev, next, i);
            w.write_bit(d != 0)?;
            if d != 0 {
                w.write_var_i32(d - 1)?;
            }
        }
        w.write_ubit_var((nl - pl) as u32)?;
        for i in pl + 1..=nl {
            w.write_ubit_var_fp(next.path[i] as i32)?;
        }
        return Ok(());
    }

    // same depth or shallower: pop (maybe zero levels), adjust the remaining components
    if pl == nl {
        codec.write_op(w, FieldOp::NonTopoComplex)?;
    } else {
        codec.write_op(w, FieldOp::PopNAndNonTopographical)?;
        w.write_ubit_var_fp((pl - nl) as i32)?;
    }
    for i in 0..=common {
        let d = delta(prev, next, i);
        w.write_bit(d != 0)?;
        if d != 0 {
            w.write_var_i32(d)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::{BitsReader, SliceReader};
    use crate::writer::BitstreamWriter;

    fn fp(parts: &[u16]) -> FieldPath {
        let mut fp = FieldPath::default();
        fp.path[..parts.len()].copy_from_slice(parts);
        fp.last = parts.len() - 1;
        fp
    }

    fn roundtrip(paths: &[FieldPath]) {
        let codec = FieldPathCodec::default();
        let mut buf = Vec::new();
        {
            let mut w = BitstreamWriter::new(&mut buf);
            let mut prev = FieldPath::default();
            for p in paths {
                write_field_path(&codec, &mut w, &prev, p).unwrap();
                prev = *p;
            }
            codec.write_op(&mut w, FieldOp::FieldPathEncodeFinish).unwrap();
            w.write_bits(32, 0).unwrap();
            w.flush().unwrap();
        }
        let mut r = SliceReader::new(&buf);
        let mut cur = FieldPath::default();
        let mut got = Vec::new();
        loop {
            r.refill();
            let op = codec.read_op(&mut r);
            if op == FieldOp::FieldPathEncodeFinish {
                break;
            }
            op.execute(&mut r, &mut cur);
            got.push(cur);
        }
        let key = |p: &FieldPath| p.path[..=p.last].to_vec();
        assert_eq!(got.iter().map(key).collect::<Vec<_>>(), paths.iter().map(key).collect::<Vec<_>>());
    }

    #[test]
    fn attribute_vector_paths() {
        // stock knife getting three attribute slots, like the skins rewrite does
        let mut paths = vec![fp(&[0]), fp(&[4, 16]), fp(&[9]), fp(&[83]), fp(&[91]), fp(&[92])];
        for slot in 0..3 {
            for field in 0..5 {
                paths.push(fp(&[92, slot, field]));
            }
        }
        paths.extend([fp(&[93]), fp(&[96]), fp(&[1200]), fp(&[1200, 3, 2, 40000])]);
        roundtrip(&paths);
    }

    #[test]
    fn random_paths() {
        // xorshift: sorted random paths of depth 1..=5 with small and large components
        let mut x: u64 = 0x9E3779B97F4A7C15;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for _ in 0..300 {
            let mut paths: Vec<Vec<u16>> = (0..next() % 60 + 1)
                .map(|_| {
                    let depth = (next() % 5 + 1) as usize;
                    (0..depth)
                        .map(|_| match next() % 4 {
                            0 => (next() % 4) as u16,
                            1 => (next() % 40) as u16,
                            2 => (next() % 2000) as u16,
                            _ => (next() % 20) as u16,
                        })
                        .collect()
                })
                .collect();
            paths.sort();
            paths.dedup();
            roundtrip(&paths.iter().map(|p| fp(p)).collect::<Vec<_>>());
        }
    }
}
