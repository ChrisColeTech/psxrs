//! Values written as little-endian 32-bit words and read back in the same order: the payload
//! of a kept record (`cache_record.rs`). A reader that runs out, or is left with words over,
//! says where, so a record that doesn't decode is rebuilt, never half used.

/// Words being written.
#[derive(Debug, Default)]
pub struct WordWriter {
    words: Vec<u32>,
}

impl WordWriter {
    pub fn word(&mut self, value: u32) {
        self.words.push(value);
    }

    pub fn flag(&mut self, value: bool) {
        self.word(u32::from(value));
    }

    pub fn wide(&mut self, value: u64) {
        self.word(value as u32);
        self.word((value >> 32) as u32);
    }

    /// A length or an index. One past `u32::MAX` can't be kept, so it is written as the most,
    /// which no reader of a real record accepts as a length.
    pub fn count(&mut self, value: usize) {
        self.word(u32::try_from(value).unwrap_or(u32::MAX));
    }

    pub fn optional(&mut self, value: Option<u32>) {
        self.flag(value.is_some());
        self.word(value.unwrap_or(0));
    }

    /// Their count, then the words.
    pub fn words(&mut self, values: &[u32]) {
        self.count(values.len());
        self.words.extend_from_slice(values);
    }

    /// Their count, then the bytes four to a word, the last one padded with zeros.
    pub fn bytes(&mut self, values: &[u8]) {
        self.count(values.len());
        for chunk in values.chunks(4) {
            let mut word = [0u8; 4];
            word[..chunk.len()].copy_from_slice(chunk);
            self.word(u32::from_le_bytes(word));
        }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.words
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .collect()
    }
}

/// Little-endian bytes as words; a part word at the end is left out.
pub fn words_of(bytes: &[u8]) -> Vec<u32> {
    let (words, _) = bytes.as_chunks::<4>();
    words.iter().map(|it| u32::from_le_bytes(*it)).collect()
}

/// Words being read.
#[derive(Debug)]
pub struct WordReader {
    words: Vec<u32>,
    at: usize,
}

impl WordReader {
    /// Refused when the bytes aren't whole words.
    pub fn new(bytes: &[u8]) -> Result<Self, String> {
        let (words, rest) = bytes.as_chunks::<4>();
        if !rest.is_empty() {
            return Err(format!("{} bytes are not whole words", bytes.len()));
        }
        let words = words.iter().map(|word| u32::from_le_bytes(*word)).collect();
        Ok(Self { words, at: 0 })
    }

    pub fn word(&mut self) -> Result<u32, String> {
        let word = self.words.get(self.at).copied();
        let ended = || format!("the words end at word {}", self.at);
        let word = word.ok_or_else(ended)?;
        self.at += 1;
        Ok(word)
    }

    pub fn flag(&mut self) -> Result<bool, String> {
        match self.word()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(format!("word {} is {other}, not a flag", self.at - 1)),
        }
    }

    pub fn wide(&mut self) -> Result<u64, String> {
        let low = u64::from(self.word()?);
        Ok(low | u64::from(self.word()?) << 32)
    }

    /// A count no greater than the words left: a corrupt count can't ask for a huge buffer.
    pub fn count(&mut self) -> Result<usize, String> {
        let count = self.word()? as usize;
        let left = self.words.len() - self.at;
        if count > left.saturating_mul(4) {
            return Err(format!("a count of {count} with {left} words left"));
        }
        Ok(count)
    }

    pub fn optional(&mut self) -> Result<Option<u32>, String> {
        let present = self.flag()?;
        let word = self.word()?;
        Ok(present.then_some(word))
    }

    pub fn words(&mut self) -> Result<Vec<u32>, String> {
        let count = self.count()?;
        let end = self.at + count;
        let words = self.words.get(self.at..end);
        let words = words.ok_or_else(|| format!("{count} words past the end"))?;
        self.at = end;
        Ok(words.to_vec())
    }

    pub fn bytes(&mut self) -> Result<Vec<u8>, String> {
        let count = self.count()?;
        let mut bytes = Vec::with_capacity(count);
        while bytes.len() < count {
            let word = self.word()?.to_le_bytes();
            let take = (count - bytes.len()).min(4);
            bytes.extend_from_slice(&word[..take]);
        }
        Ok(bytes)
    }

    /// Refused when words are left over: the record holds more than its reader knows.
    pub fn finish(&self) -> Result<(), String> {
        match self.words.len() - self.at {
            0 => Ok(()),
            left => Err(format!("{left} words left over")),
        }
    }
}

#[cfg(test)]
#[path = "tests/words.rs"]
mod tests;
