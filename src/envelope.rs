//! A dual-signed envelope: a BLAKE3 content identity and two distinct Ed25519 signatures.
//!
//! The point of the example: a refusing check. One signature is `signature-absent`; the same key twice is
//! `signature-not-dual`; changed bytes are `envelope-tampered`. Each refusal has a name so a caller can tell
//! what is wrong instead of being told "invalid".
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

pub struct CheckRow {
    pub state: &'static str,
    pub check: &'static str,
    pub detail: String,
}

impl CheckRow {
    fn held(check: &'static str, detail: impl Into<String>) -> Self {
        Self { state: "held", check, detail: detail.into() }
    }
    fn refused(check: &'static str, detail: impl Into<String>) -> Self {
        Self { state: "refused", check, detail: detail.into() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Envelope {
    /// What is being claimed, as canonical JSON text. The digest covers these bytes.
    pub claim: String,
    /// BLAKE3 of `claim`.
    pub digest: String,
    /// Exactly two distinct Ed25519 public keys, hex.
    pub signers: Vec<String>,
    /// Exactly two signatures over `claim.as_bytes()`, hex.
    pub signatures: Vec<String>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).ok())
        .collect()
}

/// Sign a claim twice with two distinct keys.
pub fn sign(claim: &str, key_a: &SigningKey, key_b: &SigningKey) -> Envelope {
    let signatures = vec![
        hex(&key_a.sign(claim.as_bytes()).to_bytes()),
        hex(&key_b.sign(claim.as_bytes()).to_bytes()),
    ];
    Envelope {
        claim: claim.to_string(),
        digest: hex(blake3::hash(claim.as_bytes()).as_bytes()),
        signers: vec![
            hex(key_a.verifying_key().as_bytes()),
            hex(key_b.verifying_key().as_bytes()),
        ],
        signatures,
    }
}

/// Verify, refusing by name.
pub fn verify(envelope: &Envelope) -> Result<String, &'static str> {
    // 1. The content identity.
    let digest = hex(blake3::hash(envelope.claim.as_bytes()).as_bytes());
    if digest != envelope.digest {
        return Err("envelope-tampered");
    }

    // 2. Two signatures.
    if envelope.signatures.len() != 2 || envelope.signers.len() != 2 {
        return Err("signature-absent");
    }

    // 3. Two DISTINCT keys. The same key twice is not a dual signature.
    if envelope.signers[0] == envelope.signers[1] {
        return Err("signature-not-dual");
    }

    // 4. Both actually verify.
    for (index, key_hex) in envelope.signers.iter().enumerate() {
        let key_bytes = unhex(key_hex).ok_or("signature-malformed")?;
        let key_array: [u8; 32] = key_bytes.try_into().map_err(|_| "signature-malformed")?;
        let key = VerifyingKey::from_bytes(&key_array).map_err(|_| "signature-malformed")?;
        let signature_bytes = unhex(&envelope.signatures[index]).ok_or("signature-malformed")?;
        let signature = Signature::from_slice(&signature_bytes).map_err(|_| "signature-malformed")?;
        key.verify(envelope.claim.as_bytes(), &signature)
            .map_err(|_| "signature-invalid")?;
    }

    Ok(format!("{digest} signed by 2 distinct keys"))
}

pub fn verify_file(path: &str) -> Result<String, String> {
    let text = std::fs::read_to_string(path).map_err(|_| "envelope-absent".to_string())?;
    let envelope: Envelope = serde_json::from_str(&text).map_err(|_| "envelope-malformed".to_string())?;
    verify(&envelope).map_err(str::to_string)
}

/// Prove every refusal fires. A check that cannot fail is not a check.
pub fn selftest() -> Vec<CheckRow> {
    use rand::rngs::OsRng;
    let mut rng = OsRng;
    let key_a = SigningKey::generate(&mut rng);
    let key_b = SigningKey::generate(&mut rng);
    let claim = r#"{"act":"read_file","path":"README.md"}"#;

    let mut rows = Vec::new();

    let good = sign(claim, &key_a, &key_b);
    rows.push(match verify(&good) {
        Ok(_) => CheckRow::held("dual-signature", "two distinct keys over the same claim"),
        Err(code) => CheckRow::refused("dual-signature", code),
    });

    let mut one = good.clone();
    one.signatures.truncate(1);
    rows.push(match verify(&one) {
        Ok(_) => CheckRow::refused("signature-absent", "a single signature was ACCEPTED"),
        Err(code) => CheckRow::held("signature-absent", code),
    });

    let mut same = good.clone();
    same.signers[1] = same.signers[0].clone();
    same.signatures[1] = same.signatures[0].clone();
    rows.push(match verify(&same) {
        Ok(_) => CheckRow::refused("signature-not-dual", "one key used twice was ACCEPTED"),
        Err(code) => CheckRow::held("signature-not-dual", code),
    });

    let mut tampered = good.clone();
    tampered.claim = r#"{"act":"write_file","path":"AGENTS.md"}"#.to_string();
    rows.push(match verify(&tampered) {
        Ok(_) => CheckRow::refused("envelope-tampered", "changed bytes were ACCEPTED"),
        Err(code) => CheckRow::held("envelope-tampered", code),
    });

    rows
}

impl Envelope {
    /// Produce two distinct Ed25519 signatures over a body, for the streaming surface's frames.
    ///
    /// This lives beside the example's own signing rather than in `stream.rs`, because a second signing path is
    /// two copies of one rule and the copies drift. The surface calls this; it does not sign its own way.
    pub fn sign_demo(body: &str) -> Result<Vec<String>, String> {
        use ed25519_dalek::Signer;
        let (key_a, key_b) = demo_keys();
        let bytes = body.as_bytes();
        Ok(vec![
            hex(&key_a.sign(bytes).to_bytes()),
            hex(&key_b.sign(bytes).to_bytes()),
        ])
    }
}

/// The surface's two signing keys, kept for the life of the process.
///
/// **This is the fix for a real defect, and the defect was serious.** The previous `sign_demo` generated both keys
/// inside the call and dropped them on return, so every frame carried two signatures and no signers. No third party
/// could verify one: not a peer, not a tool, and not this process either. There was no public key anywhere, ever.
///
/// An outside auditor found it, and was right. The frames were signature-shaped and proved nothing, which is
/// `signature-absent`, a family collision code, committed by the instrument whose job is to catch it.
///
/// So the keys are generated once and kept, and `demo_signers()` publishes them. A signature nobody can check is a
/// decoration, and the family register does not accept a decoration in place of a signature.
fn demo_keys() -> &'static (SigningKey, SigningKey) {
    use std::sync::OnceLock;
    static KEYS: OnceLock<(SigningKey, SigningKey)> = OnceLock::new();
    KEYS.get_or_init(|| {
        use rand::rngs::OsRng;
        let mut rng = OsRng;
        // Two distinct keys, generated once. A second call signs with the SAME pair, which is what makes a
        // sequence of frames checkable against one another.
        (SigningKey::generate(&mut rng), SigningKey::generate(&mut rng))
    })
}

/// The public keys, so a verifier holding only the frame has what it needs.
///
/// Published because a key a peer cannot reach is a key a peer cannot check against. That is the whole reason the
/// previous version was unverifiable, and it is why this function exists rather than being folded into signing.
pub fn demo_signers() -> Vec<String> {
    let (key_a, key_b) = demo_keys();
    vec![
        hex(key_a.verifying_key().as_bytes()),
        hex(key_b.verifying_key().as_bytes()),
    ]
}
