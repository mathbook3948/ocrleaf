# Security policy

ocrleaf reads images that a program hands it, often from untrusted sources. A bug in ocrleaf can crash that program, hang it, or exhaust its memory, so please report one privately.

## Supported versions

Below 1.0, security fixes go to the `main` branch and into the next release, and only the latest release is supported.

## Report a vulnerability

Do not open a public issue for a vulnerability.

Report it through [GitHub private vulnerability reporting](https://github.com/mathbook3948/ocrleaf/security/advisories/new). Include:

- the version or commit you tested,
- the operating system,
- the image, or the smallest one you can make, that shows the problem, and
- what an attacker can do with it.

The maintainer aims to acknowledge a report within 7 days and to share an assessment within 30 days.
Replies come in the advisory, and you can follow the fix there.

## In scope

- An image that makes ocrleaf panic, hang, or use more memory than its documented bound.
- An image that makes ocrleaf read or write outside the bytes it was given.

## Out of scope

- Attacks that need control of the host program or its process.
- Text that ocrleaf misreads, which is a bug report, not a vulnerability.
