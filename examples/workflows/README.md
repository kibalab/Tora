# Build a wiki in CI

Copy one example into a wiki repository with `tora.yml` and `docs/` at its root. Both examples run `tora check` before `tora build`.

## Publish on GitHub Pages

1. Copy [pages.yml](pages.yml) to `.github/workflows/pages.yml`.
2. If your publishing branch differs from `main`, update both `branches` and the `github.ref` condition.
3. Under **Settings → Pages → Build and deployment → Source**, select **GitHub Actions**.
4. Push to the publishing branch or open **Actions → Publish Tora wiki → Run workflow** and select that branch.

The build downloads the Linux CLI for the pinned [release](https://github.com/kibalab/Tora/releases) and checks its SHA-256 digest. Change `VERSION` to upgrade. The build uses the Pages URL, including the project path or custom domain. Only `dist/` is published. See [GitHub Pages workflows](https://docs.github.com/pages/getting-started-with-github-pages/using-custom-workflows-with-github-pages) for the deployment permissions.

## Archive a build in Jenkins

Copy [Jenkinsfile](Jenkinsfile) to the repository root. Use a Linux agent with a verified Tora CLI on its PATH and adjust the `linux` label to match. Configure a pipeline to use the Jenkinsfile from source control. After a successful run, download the static files from **Build Artifacts**. The example archives `dist/` locally and uses no deployment credentials.
