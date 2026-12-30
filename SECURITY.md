# Security policy

The latest published 0.15.x beta is the supported branch for security fixes. Update to the latest patch before submitting a report when safe to do so.

[Report a vulnerability privately](https://github.com/kibalab/Tora/security/advisories/new). Include the affected version, platform, impact, a minimal example made from synthetic data, and any relevant build options. Remove tokens, passwords, personal information, private documents and internal addresses. Please keep sensitive details out of public issues, pull requests and screenshots.

Maintainers will review reports privately, coordinate fixes and publish advisories when appropriate. A report about another project or hosting provider should go to that project's maintainers.

## Safe use

- Publish only public content. Alternate branches, embedded source snippets, indexes, attachments and generated metadata can all be read by visitors.
- Bind local editing tools to loopback. Use isolated runners without production secrets for projects and pull requests from other people.
- Check downloads against the release's SHA256SUMS. The initial Windows packages are unsigned.
- Back up your wiki before upgrading. Studio keeps projects in the browser's local storage for that site and browser profile. Export important work before clearing site data.
