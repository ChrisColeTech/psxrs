//! Builds the tANS state lookup table from normalized symbol frequencies.

use super::tans_table::Table;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Entry {
    pub(crate) mask: u32,
    pub(crate) bits: u8,
    pub(crate) symbol: u8,
    pub(crate) base: u16,
}

pub(crate) fn build(table: &Table, l_bits: u32) -> Option<Vec<Entry>> {
    let size = 1usize << l_bits;
    let left = size.checked_sub(table.singles.len())?;
    let quarter = left >> 2;
    let mut pointers = [0usize; 4];
    let mut next = quarter + usize::from(left & 3 > 0);
    pointers[1] = next;
    next += quarter + usize::from(left & 3 > 1);
    pointers[2] = next;
    next += quarter + usize::from(left & 3 > 2);
    pointers[3] = next;
    let mut lut = vec![Entry::default(); size];
    for (index, &symbol) in table.singles.iter().enumerate() {
        *lut.get_mut(left + index)? = Entry {
            mask: (1 << l_bits) - 1,
            bits: l_bits as u8,
            symbol,
            base: 0,
        };
    }
    let mut weight_sum = 0i32;
    for &(symbol, weight) in &table.weighted {
        place_weight(
            &mut lut,
            &mut pointers,
            symbol,
            weight as i32,
            weight_sum,
            l_bits,
        )?;
        weight_sum += weight as i32;
    }
    Some(lut)
}

fn place_weight(
    lut: &mut [Entry],
    pointers: &mut [usize; 4],
    symbol: u8,
    weight: i32,
    weight_sum: i32,
    l_bits: u32,
) -> Option<()> {
    if weight <= 4 {
        let mut slots = ((1u32 << weight) - 1) << (weight_sum & 3);
        slots |= slots >> 4;
        for current in weight..weight * 2 {
            let lane = slots.trailing_zeros() as usize;
            slots &= slots.wrapping_sub(1);
            let shift = l_bits.checked_sub(31 - (current as u32).leading_zeros())?;
            let at = *pointers.get(lane)?;
            pointers[lane] += 1;
            *lut.get_mut(at)? = Entry {
                mask: (1 << shift) - 1,
                bits: shift as u8,
                symbol,
                base: (((lut.len() - 1) as u32) & ((current as u32) << shift)) as u16,
            };
        }
        return Some(());
    }
    let symbol_bits = 31 - (weight as u32).leading_zeros();
    let mut shift = l_bits as i32 - symbol_bits as i32;
    if shift < 1 {
        return None;
    }
    let mut entry = Entry {
        mask: (1 << shift) - 1,
        bits: shift as u8,
        symbol,
        base: (((lut.len() - 1) as i32) & (weight << shift)) as u16,
    };
    let mut step = 1i32 << shift;
    let mut split = (1i32 << (symbol_bits + 1)) - weight;
    for (lane, pointer) in pointers.iter_mut().enumerate() {
        let number = (weight + ((weight_sum - lane as i32 - 1) & 3)) >> 2;
        let first = split.min(number);
        put(lut, pointer, &mut entry, first, step)?;
        split -= first;
        if first < number {
            shift -= 1;
            if shift < 0 {
                return None;
            }
            step >>= 1;
            entry.bits = shift as u8;
            entry.mask >>= 1;
            entry.base = 0;
            put(lut, pointer, &mut entry, number - first, step)?;
            split = weight;
        }
    }
    Some(())
}

fn put(lut: &mut [Entry], at: &mut usize, entry: &mut Entry, count: i32, step: i32) -> Option<()> {
    for _ in 0..count {
        *lut.get_mut(*at)? = *entry;
        *at += 1;
        entry.base = entry.base.wrapping_add(step as u16);
    }
    Some(())
}
