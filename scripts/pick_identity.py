#!/usr/bin/env python3
"""Keeps one signing identity out of a keychain export, so that CI is given that certificate and
its key and no other (scripts/ci_secrets.sh).

usage: python3 -I scripts/pick_identity.py <certificate name>

Reads what `openssl pkcs12 -nodes` writes on standard input and writes the certificate of that
name followed by its private key on standard output. Keys stay in memory.
"""
import re
import subprocess
import sys

BLOCK = re.compile(
    r"Bag Attributes(?P<attributes>.*?)"
    r"(?P<pem>-----BEGIN (?P<kind>[A-Z ]+)-----.*?-----END (?P=kind)-----)",
    re.S,
)


def names(certificate):
    """The common names of a certificate's subject."""
    subject = subprocess.run(
        ["/usr/bin/openssl", "x509", "-noout", "-subject", "-nameopt", "utf8,sep_multiline"],
        input=certificate, capture_output=True, text=True, check=True,
    ).stdout
    return [line.strip()[3:] for line in subject.splitlines() if line.strip().startswith("CN=")]


def main(wanted):
    certificates, keys = [], {}
    for block in BLOCK.finditer(sys.stdin.read()):
        # A certificate and its key carry the same id in the export.
        found = re.search(r"localKeyID: *([0-9A-Fa-f ]+)", block["attributes"])
        identity = found.group(1).strip() if found else None
        if block["kind"] == "CERTIFICATE":
            certificates.append((identity, block["pem"]))
        elif identity and block["kind"].endswith("PRIVATE KEY"):
            keys[identity] = block["pem"]
    matches = [(pem, keys[i]) for i, pem in certificates if i in keys and wanted in names(pem)]
    if len(matches) != 1:
        sys.exit(f"{len(matches)} certificates with a key are named '{wanted}', not one")
    print(*matches[0], sep="\n")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
