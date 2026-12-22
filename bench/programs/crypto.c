// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
// Cryptography, with vectors anybody can check: saved games, launchers and copy protections use it.
#define WIN32_NO_STATUS
#include "check.h"
#undef WIN32_NO_STATUS
#include <ntstatus.h>
#include <bcrypt.h>
#include <dpapi.h>
#include <wincrypt.h>

#ifndef STATUS_AUTH_TAG_MISMATCH
#define STATUS_AUTH_TAG_MISMATCH ((NTSTATUS)0xc000a002)
#endif
#define GOOD(status) CHECK(BCRYPT_SUCCESS(status))

static BOOL is_hex(const void *bytes, size_t size, const char *expected)
{
    char text[3];

    if (strlen(expected) != 2 * size) return FALSE;
    for (size_t i = 0; i < size; i++) {
        snprintf(text, sizeof text, "%02x", ((const unsigned char *)bytes)[i]);
        if (memcmp(text, expected + 2 * i, 2)) return FALSE;
    }
    return TRUE;
}

static void from_hex(const char *text, unsigned char *bytes)
{
    unsigned value;

    for (; *text && sscanf(text, "%2x", &value) == 1; text += 2) *bytes++ = value;
}

static void check_hashes(void)
{
    static const struct {
        const WCHAR *name;
        const char *key, *expected;
    } vectors[] = {
        { L"MD5", NULL, "900150983cd24fb0d6963f7d28e17f72" },
        { L"SHA1", NULL, "a9993e364706816aba3e25717850c26c9cd0d89d" },
        { L"SHA256", NULL, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad" },
        { L"SHA512", NULL, "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a"
                           "2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f" },
        { L"SHA256", "key", "9c196e32dc0175f86f4b1cb89289d6619de6bee699e4c378e68309ed97a1a6ab" },
    };

    for (size_t i = 0; i < COUNT(vectors); i++) {
        BCRYPT_ALG_HANDLE algorithm;
        BCRYPT_HASH_HANDLE hash;
        unsigned char result[64];
        DWORD size = 0, unused;
        const char *key = vectors[i].key;

        GOOD(BCryptOpenAlgorithmProvider(&algorithm, vectors[i].name, NULL, key ? BCRYPT_ALG_HANDLE_HMAC_FLAG : 0));
        GOOD(BCryptGetProperty(algorithm, BCRYPT_HASH_LENGTH, (UCHAR *)&size, sizeof size, &unused, 0));
        GOOD(BCryptCreateHash(algorithm, &hash, NULL, 0, (UCHAR *)key, key ? strlen(key) : 0, 0));
        GOOD(BCryptHashData(hash, (UCHAR *)"a", 1, 0));
        GOOD(BCryptHashData(hash, (UCHAR *)"bc", 2, 0));
        GOOD(BCryptFinishHash(hash, result, size, 0));
        CHECK(is_hex(result, size, vectors[i].expected));
        BCryptDestroyHash(hash);
        BCryptCloseAlgorithmProvider(algorithm, 0);
    }
}

static void check_ciphers(void)
{
    BCRYPT_ALG_HANDLE algorithm;
    BCRYPT_KEY_HANDLE key;
    unsigned char bytes[16], text[16], result[16], again[16], tag[16], nonce[12] = { 0 };
    DWORD size;

    for (int i = 0; i < 16; i++) {
        bytes[i] = i;
        text[i] = i * 0x11;
    }
    GOOD(BCryptOpenAlgorithmProvider(&algorithm, BCRYPT_AES_ALGORITHM, NULL, 0));
    GOOD(BCryptSetProperty(algorithm, BCRYPT_CHAINING_MODE, (UCHAR *)BCRYPT_CHAIN_MODE_ECB, sizeof BCRYPT_CHAIN_MODE_ECB, 0));
    GOOD(BCryptGenerateSymmetricKey(algorithm, &key, NULL, 0, bytes, sizeof bytes, 0));
    GOOD(BCryptEncrypt(key, text, 16, NULL, NULL, 0, result, 16, &size, 0));
    CHECK(size == 16 && is_hex(result, 16, "69c4e0d86a7b0430d8cdb78070b4c55a"));
    GOOD(BCryptDecrypt(key, result, 16, NULL, NULL, 0, again, 16, &size, 0));
    CHECK(!memcmp(again, text, 16));
    BCryptDestroyKey(key);

    GOOD(BCryptSetProperty(algorithm, BCRYPT_CHAINING_MODE, (UCHAR *)BCRYPT_CHAIN_MODE_GCM, sizeof BCRYPT_CHAIN_MODE_GCM, 0));
    memset(bytes, 0, sizeof bytes);
    memset(text, 0, sizeof text);
    GOOD(BCryptGenerateSymmetricKey(algorithm, &key, NULL, 0, bytes, sizeof bytes, 0));
    BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO info;
    BCRYPT_INIT_AUTH_MODE_INFO(info);
    info.pbNonce = nonce;
    info.cbNonce = sizeof nonce;
    info.pbTag = tag;
    info.cbTag = sizeof tag;
    GOOD(BCryptEncrypt(key, text, 16, &info, NULL, 0, result, 16, &size, 0));
    CHECK(is_hex(result, 16, "0388dace60b6a392f328c2b971b2fe78") && is_hex(tag, 16, "ab6e47d42cec13bdf53a67b21257bddf"));
    tag[0] ^= 1;
    CHECK(BCryptDecrypt(key, result, 16, &info, NULL, 0, again, 16, &size, 0) == STATUS_AUTH_TAG_MISMATCH);
    BCryptDestroyKey(key);
    BCryptCloseAlgorithmProvider(algorithm, 0);
}

// Without a vector, Windows starts from zero.
static void check_chaining(const WCHAR *name, int key_size, const WCHAR *mode, size_t mode_size, const char *expected)
{
    BCRYPT_ALG_HANDLE algorithm;
    BCRYPT_KEY_HANDLE keys[2];
    unsigned char bytes[32], text[32], result[2][32], again[32], vector[16] = { 0 };
    DWORD size, block, unused;

    for (int i = 0; i < 32; i++) bytes[i] = text[i] = i;
    GOOD(BCryptOpenAlgorithmProvider(&algorithm, name, NULL, 0));
    GOOD(BCryptSetProperty(algorithm, BCRYPT_CHAINING_MODE, (UCHAR *)mode, mode_size, 0));
    GOOD(BCryptGetProperty(algorithm, BCRYPT_BLOCK_LENGTH, (UCHAR *)&block, sizeof block, &unused, 0));
    for (int i = 0; i < 2; i++) {
        GOOD(BCryptGenerateSymmetricKey(algorithm, &keys[i], NULL, 0, bytes, key_size, 0));
        GOOD(BCryptEncrypt(keys[i], text, 32, NULL, i ? vector : NULL, i ? block : 0, result[i], 32, &size, 0));
        CHECK(size == 32);
        BCryptDestroyKey(keys[i]);
    }
    CHECK(is_hex(result[0], 32, expected) && !memcmp(result[0], result[1], 32));
    GOOD(BCryptGenerateSymmetricKey(algorithm, &keys[0], NULL, 0, bytes, key_size, 0));
    GOOD(BCryptDecrypt(keys[0], result[0], 32, NULL, NULL, 0, again, 32, &size, 0));
    CHECK(size == 32 && !memcmp(again, text, 32));
    BCryptDestroyKey(keys[0]);
    BCryptCloseAlgorithmProvider(algorithm, 0);
}

static void check_agreement(void)
{
    // The first vector of NIST for P-256, and the SHA-1 of what both sides find.
    static const char other[] = "700c48f77f56584c5cc632ca65640db91b6bacce3a4df6b42ce7cc838833d287"
                                "db71e509e3fd9b060ddb20ba5c51dcc5948d46fbf640dfe0441782cab85fa4ac";
    static const char own[] = "ead218590119e8876b29146ff89ca61770c4edbbf97d38ce385ed281d8a6b230"
                              "28af61281fd35e2fa7002523acc85a429cb06ee6648325389f59edfce1405141"
                              "7d7dc5f71eb29ddaf80d6214632eeae03d9058af1fb6d22ed80badb62bc1a534";
    BCRYPT_ALG_HANDLE algorithm;
    BCRYPT_KEY_HANDLE private, public;
    BCRYPT_SECRET_HANDLE secret;
    struct {
        BCRYPT_ECCKEY_BLOB header;
        unsigned char bytes[96];
    } blob = { { BCRYPT_ECDH_PRIVATE_P256_MAGIC, 32 } };
    unsigned char result[20];
    DWORD size;

    GOOD(BCryptOpenAlgorithmProvider(&algorithm, BCRYPT_ECDH_P256_ALGORITHM, NULL, 0));
    from_hex(own, blob.bytes);
    GOOD(BCryptImportKeyPair(algorithm, NULL, BCRYPT_ECCPRIVATE_BLOB, &private, (UCHAR *)&blob, sizeof blob, 0));
    blob.header.dwMagic = BCRYPT_ECDH_PUBLIC_P256_MAGIC;
    from_hex(other, blob.bytes);
    GOOD(BCryptImportKeyPair(algorithm, NULL, BCRYPT_ECCPUBLIC_BLOB, &public, (UCHAR *)&blob, sizeof blob - 32, 0));
    GOOD(BCryptSecretAgreement(private, public, &secret, 0));
    GOOD(BCryptDeriveKey(secret, BCRYPT_KDF_HASH, NULL, result, sizeof result, &size, 0));
    CHECK(size == 20 && is_hex(result, 20, "381ae083bf9ff3bb49730a96d4e55aabae1c42da"));
    BCryptDestroySecret(secret);
    BCryptDestroyKey(private);
    BCryptDestroyKey(public);
    BCryptCloseAlgorithmProvider(algorithm, 0);
}

static void check_signatures(void)
{
    BCRYPT_PKCS1_PADDING_INFO padding = { BCRYPT_SHA256_ALGORITHM };
    BCRYPT_ALG_HANDLE algorithm;
    BCRYPT_KEY_HANDLE key, keys[2], others[2];
    BCRYPT_SECRET_HANDLE secret;
    BCRYPT_OAEP_PADDING_INFO oaep = { BCRYPT_SHA1_ALGORITHM };
    unsigned char hash[32], signature[256], blob[256], shared[2][20];
    DWORD size;

    memset(hash, 7, sizeof hash);
    GOOD(BCryptOpenAlgorithmProvider(&algorithm, BCRYPT_RSA_ALGORITHM, NULL, 0));
    GOOD(BCryptGenerateKeyPair(algorithm, &key, 2048, 0));
    GOOD(BCryptFinalizeKeyPair(key, 0));
    GOOD(BCryptSignHash(key, &padding, hash, sizeof hash, signature, sizeof signature, &size, BCRYPT_PAD_PKCS1));
    CHECK(size == sizeof signature);
    GOOD(BCryptVerifySignature(key, &padding, hash, sizeof hash, signature, size, BCRYPT_PAD_PKCS1));
    hash[3]++;
    CHECK(BCryptVerifySignature(key, &padding, hash, sizeof hash, signature, size, BCRYPT_PAD_PKCS1) == STATUS_INVALID_SIGNATURE);
    for (int i = 0; i < 2; i++) {
        ULONG kind = i ? BCRYPT_PAD_OAEP : BCRYPT_PAD_PKCS1;
        void *how = i ? &oaep : NULL;
        GOOD(BCryptEncrypt(key, hash, sizeof hash, how, NULL, 0, signature, sizeof signature, &size, kind));
        CHECK(size == sizeof signature);
        GOOD(BCryptDecrypt(key, signature, sizeof signature, how, NULL, 0, blob, sizeof blob, &size, kind));
        CHECK(size == sizeof hash && !memcmp(blob, hash, sizeof hash));
    }
    BCryptDestroyKey(key);
    BCryptCloseAlgorithmProvider(algorithm, 0);

    // Two sides agree on a secret, as for every https connection.
    GOOD(BCryptOpenAlgorithmProvider(&algorithm, BCRYPT_ECDH_P256_ALGORITHM, NULL, 0));
    for (int i = 0; i < 2; i++) {
        GOOD(BCryptGenerateKeyPair(algorithm, &keys[i], 256, 0));
        GOOD(BCryptFinalizeKeyPair(keys[i], 0));
        GOOD(BCryptExportKey(keys[i], NULL, BCRYPT_ECCPUBLIC_BLOB, blob, sizeof blob, &size, 0));
        GOOD(BCryptImportKeyPair(algorithm, NULL, BCRYPT_ECCPUBLIC_BLOB, &others[i], blob, size, 0));
    }
    for (int i = 0; i < 2; i++) {
        GOOD(BCryptSecretAgreement(keys[i], others[!i], &secret, 0));
        GOOD(BCryptDeriveKey(secret, BCRYPT_KDF_HASH, NULL, shared[i], sizeof shared[i], &size, 0));
        CHECK(size == sizeof shared[i]);
        BCryptDestroySecret(secret);
    }
    CHECK(!memcmp(shared[0], shared[1], sizeof shared[0]));
    for (int i = 0; i < 2; i++) {
        BCryptDestroyKey(keys[i]);
        BCryptDestroyKey(others[i]);
    }
    BCryptCloseAlgorithmProvider(algorithm, 0);
}

void test_crypto(void)
{
    unsigned char some[32], other[32];
    DWORD size;

    check_hashes();
    check_ciphers();
#define MODE(mode) mode, sizeof mode
    check_chaining(BCRYPT_AES_ALGORITHM, 16, MODE(BCRYPT_CHAIN_MODE_CBC),
                   "0a940bb5416ef045f1c39458c653ea5a3cf456b4ca488aa383c79c98b34797cb");
    check_chaining(BCRYPT_AES_ALGORITHM, 32, MODE(BCRYPT_CHAIN_MODE_CBC),
                   "5a6e045708fb7196f02e553d02c3a692c77147ebd5121de8d0fae7762423b6bf");
    check_chaining(BCRYPT_AES_ALGORITHM, 16, MODE(BCRYPT_CHAIN_MODE_CFB),
                   "c64137d86f65641d2ba0adee67ba9b5fcfe9da8af4ca598cd5733c151826bf8f");
    check_chaining(BCRYPT_3DES_ALGORITHM, 24, MODE(BCRYPT_CHAIN_MODE_CBC),
                   "58ed248f77f6b19eac45bbf80595c5c0067664a7f6262d60edb2c9b043c9ecce");
#undef MODE
    check_agreement();
    check_signatures();
    GOOD(BCryptGenRandom(NULL, some, sizeof some, BCRYPT_USE_SYSTEM_PREFERRED_RNG));
    GOOD(BCryptGenRandom(NULL, other, sizeof other, BCRYPT_USE_SYSTEM_PREFERRED_RNG));
    CHECK(memcmp(some, other, sizeof some));

    // The interface before Vista.
    HCRYPTPROV provider;
    HCRYPTHASH hash;
    CHECK(CryptAcquireContextW(&provider, NULL, NULL, PROV_RSA_AES, CRYPT_VERIFYCONTEXT));
    CHECK(CryptGenRandom(provider, sizeof other, other) && memcmp(some, other, sizeof some));
    CHECK(CryptCreateHash(provider, CALG_SHA1, 0, 0, &hash) && CryptHashData(hash, (BYTE *)"abc", 3, 0));
    size = sizeof other;
    CHECK(CryptGetHashParam(hash, HP_HASHVAL, other, &size, 0));
    CHECK(size == 20 && is_hex(other, 20, "a9993e364706816aba3e25717850c26c9cd0d89d"));
    CryptDestroyHash(hash);
    CryptReleaseContext(provider, 0);

    // Launchers keep their session this way.
    DATA_BLOB clear = { 6, (BYTE *)"secret" }, hidden = { 0 }, back = { 0 };
    CHECK(CryptProtectData(&clear, L"check", NULL, NULL, NULL, CRYPTPROTECT_UI_FORBIDDEN, &hidden));
    CHECK(CryptUnprotectData(&hidden, NULL, NULL, NULL, NULL, CRYPTPROTECT_UI_FORBIDDEN, &back));
    CHECK(back.cbData == 6 && !memcmp(back.pbData, "secret", 6));
    LocalFree(hidden.pbData);
    LocalFree(back.pbData);

    HCERTSTORE store = CertOpenSystemStoreW(0, L"ROOT");
    const CERT_CONTEXT *certificate = NULL;
    int count = 0;
    while ((certificate = CertEnumCertificatesInStore(store, certificate))) count++;
    say("  %d authorities are trusted", count);
    CHECK(count >= 10);
    CertCloseStore(store, 0);
}
