// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use des::cipher::block_padding::Pkcs7;
use des::cipher::{BlockEncryptMut, KeyIvInit};
use des::TdesEde3;
use sha1::{Digest, Sha1};

const USER: &[u8] = b"steamuser\0";
const SENTENCE: &[u8] = b"I'm hunting wabbits";
const MARK: &[u8; 16] = b"Wine Crypt32 ok\0";
const TRIPLE_DES: u32 = 0x6603;
const SHA_1: u32 = 0x8004;

fn stretched(sum: &[u8]) -> [u8; 24] {
    let half = |pad: u8| {
        let mut block = [pad; 64];
        for (byte, other) in block.iter_mut().zip(sum) {
            *byte ^= other;
        }
        Sha1::digest(block)
    };
    let mut key = [0; 24];
    let bytes = half(0x36).into_iter().chain(half(0x5C));
    key.iter_mut()
        .zip(bytes)
        .for_each(|(byte, other)| *byte = other);
    key
}

pub(crate) fn protected(data: &[u8], entropy: &[u8], salt: &[u8; 16]) -> Vec<u8> {
    protected_for(USER, data, entropy, salt)
}

fn protected_for(user: &[u8], data: &[u8], entropy: &[u8], salt: &[u8; 16]) -> Vec<u8> {
    let sum = [user, SENTENCE, salt, entropy]
        .iter()
        .fold(Sha1::new(), |sum, part| sum.chain_update(part));
    let key = stretched(&sum.finalize());
    let cipher = cbc::Encryptor::<TdesEde3>::new(&key.into(), &[0; 8].into())
        .encrypt_padded_vec_mut::<Pkcs7>(data);

    let mut blob = Vec::new();
    let number = |blob: &mut Vec<u8>, value: u32| blob.extend(value.to_le_bytes());
    let sized = |blob: &mut Vec<u8>, bytes: &[u8]| {
        blob.extend((bytes.len() as u32).to_le_bytes());
        blob.extend(bytes);
    };
    for _ in 0..2 {
        number(&mut blob, 1);
        blob.extend(MARK);
    }
    number(&mut blob, 0);
    sized(&mut blob, &[0; 2]);
    number(&mut blob, TRIPLE_DES);
    number(&mut blob, 168);
    sized(&mut blob, MARK);
    number(&mut blob, 0);
    number(&mut blob, SHA_1);
    number(&mut blob, 160);
    sized(&mut blob, salt);
    sized(&mut blob, &cipher);
    sized(&mut blob, &Sha1::digest(data));
    blob
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "writes a file for a check by hand"]
    fn for_wine() {
        let wanted = std::env::var("SECRET").unwrap();
        let parts: Vec<&str> = wanted.split('|').collect();
        let user = format!("{}\0", parts[0]);
        let (entropy, data) = (parts[1].as_bytes(), parts[2].as_bytes());
        let blob = protected_for(user.as_bytes(), data, entropy, &[7; 16]);
        std::fs::write(parts[3], blob).unwrap();
    }

    #[test]
    fn wine_opens_it() {
        let blob = protected_for(b"root\0", b"a token", b"account", &[7; 16]);
        assert_eq!(blob.len(), 146);
        let sum: String = (Sha1::digest(&blob).iter())
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(sum, "5e754ae6c4d9358f79df099dcfd3d4f2676f4e02");
    }
}
