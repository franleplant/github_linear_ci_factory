"""Writes the signed answers in tests/saml. Needs `pip install signxml`. Only run it to add a case:
each run makes new keys, which are thrown away.
"""

import datetime
import pathlib

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import rsa
import signxml.signer
from lxml import etree
from signxml import DigestAlgorithm, SignatureConfiguration, SignatureMethod, XMLSigner, methods

here = pathlib.Path(__file__).parent / "saml"
P, A = "urn:oasis:names:tc:SAML:2.0:protocol", "urn:oasis:names:tc:SAML:2.0:assertion"

# Extra white space, attributes out of order, a default namespace inside, and characters that are
# written differently once canonical, because those are where implementations differ.
ANSWER = f"""<samlp:Response xmlns:samlp="{P}" xmlns:unused="urn:unused" xmlns:xs="http://www.w3.org/2001/XMLSchema"
   Version="2.0"   ID="_r1" InResponseTo="_request1" Destination="https://p.example/auth/sso/saml">
  <saml:Issuer xmlns:saml="{A}">https://id.example/saml</saml:Issuer>
  <samlp:Status><samlp:StatusCode Value="urn:oasis:names:tc:SAML:2.0:status:Success"/></samlp:Status>
  <saml:Assertion xmlns:saml="{A}" Version="2.0" ID="_a1" IssueInstant="2027-01-15T08:00:00Z"
      xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
    <saml:Issuer>https://id.example/saml</saml:Issuer>
    <saml:Subject>
      <saml:NameID Format="urn:oasis:names:tc:SAML:2.0:nameid-format:persistent">u-7</saml:NameID>
      <saml:SubjectConfirmation Method="urn:oasis:names:tc:SAML:2.0:cm:bearer"><saml:SubjectConfirmationData
        Recipient="https://p.example/auth/sso/saml" NotOnOrAfter="2027-01-15T08:05:00.000Z" InResponseTo="_request1"/></saml:SubjectConfirmation>
    </saml:Subject>
    <saml:Conditions NotOnOrAfter="2027-01-15T08:05:00Z" NotBefore="2027-01-15T07:59:00Z">
      <saml:AudienceRestriction><saml:Audience>https://p.example/acme</saml:Audience></saml:AudienceRestriction>
    </saml:Conditions>
    <saml:AuthnStatement AuthnInstant="2027-01-15T07:59:59Z" SessionIndex="_s1"/>
    <saml:AttributeStatement>
      <saml:Attribute Name="http://schemas.xmlsoap.org/ws/2005/05/identity/claims/emailaddress"><saml:AttributeValue
        xsi:type="xs:string">Ana@Example.com</saml:AttributeValue></saml:Attribute>
      <saml:Attribute Name="displayName" FriendlyName="a &quot;b&quot; &#9;&lt;c>"><saml:AttributeValue><![CDATA[Ana & Söhne <x>]]></saml:AttributeValue></saml:Attribute>
      <extra xmlns="urn:extra" b="1" a="2"><inner xmlns="">t</inner></extra>
    </saml:AttributeStatement>
  </saml:Assertion>
</samlp:Response>"""


def certificate(name):
    key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
    who = x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, name)])
    day = datetime.datetime(2026, 1, 1)
    cert = (
        x509.CertificateBuilder().subject_name(who).issuer_name(who).public_key(key.public_key())
        .serial_number(1).not_valid_before(day).not_valid_after(day + datetime.timedelta(days=36500))
        .sign(key, hashes.SHA256())
    )
    pem = cert.public_bytes(serialization.Encoding.PEM).decode()
    (here / f"{name}.pem").write_text(pem)
    return key, pem


def sign(root, part, key, pem, inclusive=None, method=SignatureMethod.RSA_SHA256, digest=DigestAlgorithm.SHA256):
    """Signs `part` where a provider does: after its issuer."""
    signer = XMLSigner(method=methods.enveloped, signature_algorithm=method, digest_algorithm=digest,
                       c14n_algorithm="http://www.w3.org/2001/10/xml-exc-c14n#")
    issuer = part.find(f"{{{A}}}Issuer")
    place = etree.Element("{http://www.w3.org/2000/09/xmldsig#}Signature", Id="placeholder",
                          nsmap={"ds": "http://www.w3.org/2000/09/xmldsig#"})
    issuer.addnext(place)
    signed = signer.sign(part, key=key, cert=pem, reference_uri="#" + part.get("ID"),
                         **({"inclusive_ns_prefixes": inclusive} if inclusive else {}))
    if part is root:
        return signed
    part.getparent().replace(part, signed)
    return root


def write(name, build):
    root = build(etree.fromstring(ANSWER))
    (here / name).write_bytes(etree.tostring(root, encoding="utf-8"))


key, pem = certificate("provider")
certificate("other")


def assertion(r, **how):
    return sign(r, r.find(f"{{{A}}}Assertion"), key, pem, **how)


write("assertion.xml", assertion)
write("response.xml", lambda r: sign(r, r, key, pem))
write("inclusive.xml", lambda r: assertion(r, inclusive=["xs", "unused"]))
write("both.xml", lambda r: sign(*(lambda x: (x, x))(assertion(r)), key, pem))
# It refuses to write weak signatures, which is what the last case needs.
signxml.signer._check_signing_algorithms = lambda *_: None
write("sha1.xml", lambda r: assertion(r, method=SignatureMethod.RSA_SHA1, digest=DigestAlgorithm.SHA1))
