# Threat and privacy model

## Assets and adversaries
Protect identity signing keys, private messages, private social graph edges, private media, payment destinations, session credentials, and user IP/location metadata. Consider malicious peers, abusive server operators, compromised clients, scraping, account takeover, spam rings, compromised relays, and legal process.

## IP handling boundaries
1. The public edge proxy is the first trusted network hop. Configure it to terminate TLS and remove inbound `Forwarded`, `X-Forwarded-For`, and vendor IP headers before forwarding to application workers; add a trusted, sanitized client-network classification only if essential.
2. Do not log raw socket peer addresses at proxy, load balancer, application, tracing, crash reporter, or analytics layers. Verify this with packet/log tests; default framework access logs may include peer addresses.
3. Apply rate limits at the edge using short-lived keyed hashes or coarse buckets. Rotate secrets; document retention and collision behavior. Hashing an IP is pseudonymization, not anonymization.
4. Workers should see only the proxy hop. Restrict worker ingress so clients cannot bypass the proxy.
5. For strict relay mode, route supported metadata requests through a separately operated privacy relay. This reduces direct origin visibility but adds latency and does not defeat browser/device fingerprinting or a malicious endpoint.

## Voice/video
- Browser clients request relay-only ICE and receive TURN credentials through authenticated signaling.
- SFU/TURN network configuration must disable peer-to-peer paths and direct candidate disclosure. Validate with WebRTC candidate inspection and external packet capture.
- Relay-only protects peers from seeing one another's network addresses; the SFU/relay operator can still observe connection metadata and may see source IP unless another relay layer is used.
- Do not claim "no IP exposure" without testing every signaling, TURN, SFU, telemetry, and fallback path.

## E2EE
Use a reviewed protocol/library; do not design custom cryptography. Verify identity keys, support safety-number/key-change notices, multi-device key management, forward secrecy, backups, group membership changes, and abuse-report flows. Server-stored ciphertext still leaks metadata such as timing, sizes, and routing identifiers.

## Non-custodial tips
The profile stores a user-supplied payment destination. The client creates a wallet deep link or QR locally. The platform never generates invoices on behalf of the creator, receives funds, holds private keys, signs transfers, or routes funds. Validate destination syntax for safe rendering only; show network/chain clearly and warn users to verify destination independently. Do not claim ownership or destination safety based on syntax validation.

## Operational controls
Minimize retention; publish a data map; encrypt at rest and in transit; separate media from feed APIs; use signed, expiring media URLs; protect against SSRF and malicious uploads; rate-limit federation; require explicit server trust; provide export/deletion; audit privileged actions; publish moderation policy and appeals; run dependency scanning and independent penetration testing.
