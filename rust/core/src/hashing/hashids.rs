//! A port of `hashids/hashids` 4.1.0 (`vendor/hashids/hashids/src/Hashids.php`), the library
//! behind PHP's `Hashids` facade, with its default alphabet.
//!
//! The port follows the PHP code step by step, on Unicode characters as PHP's `mb_*` functions
//! do, so a salt with non-ASCII characters shuffles the same way. Numbers are `u128`, where PHP
//! uses arbitrary precision (GMP): [`Hashids::decode`] rejects a hash of a number past
//! `u128::MAX`, which PHP would decode into a numeric string.

/// PHP's default alphabet.
const ALPHABET: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890";
/// PHP's `$seps`.
const SEPS: &str = "cfhistuCFHISTU";
/// PHP's `GUARD_DIV`.
const GUARD_DIV: usize = 12;

/// Encodes numbers into hashes and back, as PHP's `new Hashids($salt, $minHashLength)` does.
#[derive(Clone, Debug)]
pub struct Hashids {
    salt: Vec<char>,
    min_length: usize,
    alphabet: Vec<char>,
    seps: Vec<char>,
    guards: Vec<char>,
}

impl Hashids {
    /// PHP's constructor with the default alphabet.
    pub fn new(salt: &str, min_length: usize) -> Self {
        let salt: Vec<char> = salt.chars().collect();
        let seps: Vec<char> = SEPS.chars().collect();
        let alphabet: Vec<char> = ALPHABET.chars().filter(|c| !seps.contains(c)).collect();
        let seps = shuffle(&seps, &salt);
        // PHP moves alphabet characters to the separators when there are too few of them
        // (alphabet / seps > 3.5). The default alphabet has 48 and 14, so it never does.
        let alphabet = shuffle(&alphabet, &salt);
        let guard_count = alphabet.len().div_ceil(GUARD_DIV);
        let (guards, alphabet) = alphabet.split_at(guard_count);

        Self {
            salt,
            min_length,
            alphabet: alphabet.to_vec(),
            seps,
            guards: guards.to_vec(),
        }
    }

    /// PHP's `encode(...$numbers)`. Returns an empty string for no numbers, as PHP does.
    pub fn encode(&self, numbers: &[u128]) -> String {
        if numbers.is_empty() {
            return String::new();
        }

        let mut alphabet = self.alphabet.clone();
        let len = alphabet.len() as u128;
        let hash_int: u128 = numbers
            .iter()
            .zip(100u128..)
            .map(|(number, modulus)| number % modulus)
            .sum();

        let lottery = alphabet[(hash_int % len) as usize];
        let mut ret = vec![lottery];
        for (i, &number) in numbers.iter().enumerate() {
            alphabet = shuffle(&alphabet, &self.lottery_salt(lottery, &alphabet));
            let last = hash(number, &alphabet);
            ret.extend_from_slice(&last);

            if i + 1 < numbers.len() {
                let number = number % (u128::from(last[0]) + i as u128);
                ret.push(self.seps[(number % self.seps.len() as u128) as usize]);
            }
        }

        if ret.len() < self.min_length {
            let index = (hash_int + u128::from(ret[0])) % self.guards.len() as u128;
            ret.insert(0, self.guards[index as usize]);

            if ret.len() < self.min_length {
                let index = (hash_int + u128::from(ret[2])) % self.guards.len() as u128;
                ret.push(self.guards[index as usize]);
            }
        }

        let half = alphabet.len() / 2;
        while ret.len() < self.min_length {
            alphabet = shuffle(&alphabet, &alphabet);
            let mut padded = alphabet[half..].to_vec();
            padded.extend_from_slice(&ret);
            padded.extend_from_slice(&alphabet[..half]);
            ret = padded;

            let excess = ret.len() - self.min_length;
            if excess > 0 {
                let start = excess / 2;
                ret = ret[start..start + self.min_length].to_vec();
            }
        }

        ret.into_iter().collect()
    }

    /// PHP's `decode($hash)`: the numbers in `hash`, or an empty list when it isn't a hash this
    /// salt and length produce. Like PHP, it trims whitespace around the hash first.
    pub fn decode(&self, hash: &str) -> Vec<u128> {
        // PHP's `trim`, and its `!$hash`, which is also true for "0".
        let hash = hash.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']);
        if hash.is_empty() || hash == "0" {
            return Vec::new();
        }

        let chars: Vec<char> = hash.chars().collect();
        let parts: Vec<&[char]> = chars
            .split(|c| *c == ' ' || self.guards.contains(c))
            .collect();
        let breakdown = parts[if matches!(parts.len(), 2 | 3) { 1 } else { 0 }];
        let Some((&lottery, breakdown)) = breakdown.split_first() else {
            return Vec::new();
        };

        let mut alphabet = self.alphabet.clone();
        let mut numbers = Vec::new();
        for sub_hash in breakdown.split(|c| *c == ' ' || self.seps.contains(c)) {
            alphabet = shuffle(&alphabet, &self.lottery_salt(lottery, &alphabet));
            match unhash(sub_hash, &alphabet) {
                Some(number) => numbers.push(number),
                // PHP would decode a number past u128 as a numeric string.
                None => return Vec::new(),
            }
        }

        if self.encode(&numbers) == hash {
            numbers
        } else {
            Vec::new()
        }
    }

    /// PHP's `mb_substr($lottery . $this->salt . $alphabet, 0, mb_strlen($alphabet))`.
    fn lottery_salt(&self, lottery: char, alphabet: &[char]) -> Vec<char> {
        std::iter::once(lottery)
            .chain(self.salt.iter().copied())
            .chain(alphabet.iter().copied())
            .take(alphabet.len())
            .collect()
    }
}

/// PHP's `shuffle($alphabet, $salt)`.
fn shuffle(alphabet: &[char], salt: &[char]) -> Vec<char> {
    let mut alphabet = alphabet.to_vec();
    if salt.is_empty() {
        return alphabet;
    }

    let mut v = 0;
    let mut p: u64 = 0;
    for i in (1..alphabet.len()).rev() {
        v %= salt.len();
        let int = u64::from(salt[v]);
        p += int;
        let j = (int + v as u64 + p) % i as u64;
        alphabet.swap(j as usize, i);
        v += 1;
    }

    alphabet
}

/// PHP's `hash($input, $alphabet)`.
fn hash(mut input: u128, alphabet: &[char]) -> Vec<char> {
    let len = alphabet.len() as u128;
    let mut hash = Vec::new();
    loop {
        hash.insert(0, alphabet[(input % len) as usize]);
        input /= len;
        if input == 0 {
            return hash;
        }
    }
}

/// PHP's `unhash($input, $alphabet)`, or `None` when the number doesn't fit a `u128`. A character
/// outside the alphabet counts as 0, as PHP's `false` from `mb_strpos` does; the re-encoding check
/// in [`Hashids::decode`] rejects such a hash either way.
fn unhash(input: &[char], alphabet: &[char]) -> Option<u128> {
    input.iter().try_fold(0u128, |number, c| {
        let position = alphabet.iter().position(|a| a == c).unwrap_or(0);
        number
            .checked_mul(alphabet.len() as u128)?
            .checked_add(position as u128)
    })
}
