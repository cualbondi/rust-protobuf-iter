use criterion::{Criterion, criterion_group, criterion_main};
use protobuf_iter::*;
use std::hint::black_box;

fn put_varint(buf: &mut Vec<u8>, mut n: u64) {
    loop {
        let b = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            buf.push(b);
            break;
        }
        buf.push(b | 0x80);
    }
}
fn zz(n: i64) -> u64 {
    ((n << 1) ^ (n >> 63)) as u64
}

fn bench(c: &mut Criterion) {
    // xorshift
    let mut s = 0x9E3779B97F4A7C15u64;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };

    // OSM-like delta coded sint64: mostly 1-3 bytes
    let mut deltas = Vec::new();
    for _ in 0..100_000 {
        let r = rnd();
        let mag = 1i64 << (r % 20);
        put_varint(&mut deltas, zz((rnd() as i64 % mag) - mag / 2));
    }
    c.bench_function("packed sint64 deltas 100k", |b| {
        b.iter(|| {
            let it: PackedIter<PackedVarint, i64> = PackedIter::new(black_box(&deltas));
            it.fold(0i64, |a, x| a.wrapping_add(x))
        })
    });

    // one-byte varints (string-table ids, versions)
    let mut small = Vec::new();
    for _ in 0..100_000 {
        put_varint(&mut small, rnd() % 128);
    }
    c.bench_function("packed 1-byte varints 100k", |b| {
        b.iter(|| {
            let it: PackedIter<PackedVarint, u32> = PackedIter::new(black_box(&small));
            it.fold(0u32, |a, x| a.wrapping_add(x))
        })
    });

    // wide varints (ids ~ 2^33)
    let mut wide = Vec::new();
    for _ in 0..100_000 {
        put_varint(&mut wide, rnd() >> 30);
    }
    c.bench_function("packed 5-byte varints 100k", |b| {
        b.iter(|| {
            let it: PackedIter<PackedVarint, u64> = PackedIter::new(black_box(&wide));
            it.fold(0u64, |a, x| a.wrapping_add(x))
        })
    });

    let mut fixed = Vec::new();
    for _ in 0..100_000 {
        fixed.extend_from_slice(&(rnd() as u32).to_le_bytes());
    }
    c.bench_function("packed fixed32 100k", |b| {
        b.iter(|| {
            let it: PackedIter<PackedValue32, u32> = PackedIter::new(black_box(&fixed));
            it.fold(0u32, |a, x| a.wrapping_add(x))
        })
    });
    c.bench_function("packed fixed32 collect 100k", |b| {
        b.iter(|| {
            let it: PackedIter<PackedValue32, u32> = PackedIter::new(black_box(&fixed));
            it.collect::<Vec<u32>>()
        })
    });

    // Message of 20k small "way"-like submessages: id varint, 2 packed fields, 1 string
    let mut msg = Vec::new();
    for i in 0..20_000u64 {
        let mut sub = Vec::new();
        sub.push(0x08);
        put_varint(&mut sub, 1_000_000_000 + i);
        sub.push(0x12);
        sub.push(4);
        sub.extend_from_slice(&[1, 2, 3, 4]);
        sub.push(0x1a);
        sub.push(4);
        sub.extend_from_slice(&[5, 6, 7, 8]);
        sub.push(0x42);
        sub.push(12);
        sub.extend_from_slice(&[9; 12]);
        msg.push(0x1a);
        put_varint(&mut msg, sub.len() as u64);
        msg.extend_from_slice(&sub);
    }
    c.bench_function("nested fields 20k x 4", |b| {
        b.iter(|| {
            let mut acc = 0u64;
            for f in MessageIter::new(black_box(&msg)) {
                for g in MessageIter::from(f.value) {
                    match g.value {
                        ParseValue::LengthDelimited(d) => acc += d.len() as u64,
                        v => acc = acc.wrapping_add(u64::from(v)),
                    }
                }
            }
            acc
        })
    });
    c.bench_function("by_tag last of 20k", |b| {
        b.iter(|| MessageIter::new(black_box(&msg)).tag::<u32>(9).next())
    });
}
criterion_group!(benches, bench);
criterion_main!(benches);
