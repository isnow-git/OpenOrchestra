# Security policy

## Supported versions

OpenOrchestra is in early development (pre-1.0). Only the latest commit on `main` is supported. Releases are not yet versioned for security maintenance.

When the project reaches 1.0, this policy will be updated to define which minor versions receive security patches.

## Reporting a vulnerability

If you believe you have found a security vulnerability in OpenOrchestra, **please do not open a public issue**.

Instead, report it privately through one of the following channels:

1. **GitHub Security Advisory** (preferred) — open a draft advisory at:
   <https://github.com/isnow-git/openorchestra/security/advisories/new>

2. **Email** — contact the maintainer directly. Include "SECURITY" in the subject line.

You should receive an acknowledgment within 7 days. We will work with you to understand and reproduce the issue, then plan a fix and coordinated disclosure.

## Scope

In-scope vulnerabilities include:

- Credential leakage through logs, traces, or error messages
- Path-traversal or command-injection in tools that accept user input
- Deserialization vulnerabilities in provider-response handling
- Cache poisoning that could cause cross-user data leakage
- Denial of service via unbounded resource consumption that bypasses the budget enforcement

Out-of-scope (please do not report):

- Self-DoS by setting unreasonably permissive budgets
- Issues in third-party LLM providers themselves (report to the provider)
- Issues in dependencies (report to the dependency's maintainers)

## Acknowledgments

Reporters of valid security issues will be credited in the release notes of the fix, unless they prefer to remain anonymous.
