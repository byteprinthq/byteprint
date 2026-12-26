# Releasing byp

A tag such as `v0.3.0` starts `.github/workflows/release.yml`. It builds `byp` for Linux and Windows, runs the tests, writes
`SHA256SUMS` and makes a **draft** release. Somebody looks at it and publishes it.

Before that, on a test panel with every extension: `bench/weight.sh <container> <address>`. It fails when a page became too heavy.

`byp self-update` and `install.sh` compare every download with `SHA256SUMS`. That finds a broken download. It does not help when
somebody gets into the project on GitHub and changes both files. A signature does: it is made with a key that is not needed to
publish, and `byp` carries the public half in itself.

## Signing is prepared and switched off

`release-key.pub` is empty. As long as it is, nothing is signed and nothing is asked for. With a key in it:

- the workflow signs `SHA256SUMS` and adds `SHA256SUMS.sig`; without the secret it stops
- `byp self-update` takes only a release signed with that key, and says so when it is not
- `install.sh` checks the signature too, with `openssl`; without `openssl` it says so and installs nothing

The first line of `SHA256SUMS` is `# byp <version>`. It is signed with the rest: a release of another program is refused, and
`byp self-update` refuses one that is older than what is installed, before it downloads it. Neither tells anybody that a newer
release exists when somebody hides it.

## Switching it on, once

Do this on your own computer, not in a workflow and not on a server.

1. Make the key. It asks for a password; choose a long one.

       openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -aes-256-cbc -out byp-release.pem

2. Write the public half into the source:

       openssl pkey -in byp-release.pem -pubout -out release-key.pub

3. Give the workflow the key without its password, as the secret `BYP_SIGNING_KEY` of the repository:

       openssl pkey -in byp-release.pem | gh secret set BYP_SIGNING_KEY

   Better: put the secret into an environment (Settings, Environments) that asks you before a release uses it, and name that
   environment in the job `publish`.
4. Keep `byp-release.pem` in two places that are not GitHub, for example a password manager and a USB stick in a drawer. The
   password goes somewhere else.
5. Commit `release-key.pub` and release. The first signed version still goes out to people whose `byp` has no key; from then on
   everybody's `byp` checks.

Never commit `byp-release.pem`, and never paste it anywhere.

## When something happens to the key

- **Lost:** a `byp` that is installed takes no new release any more. Make a new key, release, and tell people to run the install
  line again once.
- **Stolen:** the same, at once. Take the releases down that you did not make, and say on the project's page which key counts.
