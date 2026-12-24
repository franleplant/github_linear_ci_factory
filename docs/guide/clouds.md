# Clouds without stored keys

A workflow can deploy to AWS, Google Cloud or Azure without a key that somebody has to keep. The cloud lets it in because Plumbline vouches for which workflow it is, and for what it runs. This is OpenID Connect, which many other services accept too.

Plumbline needs an address that the cloud can reach, beginning with `https://`.

## Say which service it is for

The workflow lists the services in `may.prove`. A person who manages its place has to allow each, signed in themselves. The step says in which environment variable it wants to find the proof. The variable names a file.

```toml
# publish.toml
name = "Publish the shop"
on = [{ by_hand = true }]
may = { prove = ["sts.amazonaws.com"], reach = ["*.amazonaws.com"] }

[[steps]]
id = "publish"
image = "amazon/aws-cli"
run = "aws s3 sync dist s3://shop"
prove = { AWS_WEB_IDENTITY_TOKEN_FILE = "sts.amazonaws.com" }
env = { AWS_ROLE_ARN = "arn:aws:iam::123456789012:role/shop", AWS_REGION = "eu-central-1" }
```

Save it, and ask what the cloud has to know:

```sh
PUBLISH=$(plumbline workflows save --place team:core - --only id < publish.toml)
plumbline workflows proofs $PUBLISH
plumbline workflows proofs $PUBLISH --only issuer
```

On the page of the workflow, "Let it in there" shows the same, as commands ready to copy.

- `issuer` is the address of who vouches.
- `services` are whom the proofs are for. A cloud calls this the audience.
- `cases` are what a run can be for, each with its `subject`. The cloud recognises the run by it.

## Let in only what needs it

Compare the subject in full. Choose the case `target` for a deployment, because then the rules of that target decide who is let in, such as which branches and whose approval. Choose `branch` for what runs after each change of a branch.

A run for a pull request or for the merge queue says so, and never has the subject of a branch or a target. Do not let in the case `test`: whoever tests the workflow decides what is in it.

Subjects are made of ids that are never used again. If someone deletes a branch or a repository and makes a new one with the same name, it is not let in. You then enter its new subject.

## AWS

Once for each account, say who vouches:

```text
aws iam create-open-id-connect-provider --url ISSUER --client-id-list sts.amazonaws.com
```

Then give the role that the workflow should have this trust policy. `HOST/PATH` is the issuer without `https://`.

```json
{
  "Version": "2012-10-17",
  "Statement": [
    {
      "Effect": "Allow",
      "Principal": { "Federated": "arn:aws:iam::123456789012:oidc-provider/HOST/PATH" },
      "Action": "sts:AssumeRoleWithWebIdentity",
      "Condition": { "StringEquals": { "HOST/PATH:aud": "sts.amazonaws.com", "HOST/PATH:sub": "SUBJECT" } }
    }
  ]
}
```

Without the condition for `sub`, every workflow of your organization is let in. The programs of AWS find `AWS_WEB_IDENTITY_TOKEN_FILE` and `AWS_ROLE_ARN` by themselves.

## Google Cloud

Make a pool, and in it a provider that stands for Plumbline:

```text
gcloud iam workload-identity-pools create builds --location=global
gcloud iam workload-identity-pools providers create-oidc plumbline \
  --location=global --workload-identity-pool=builds \
  --issuer-uri=ISSUER --attribute-mapping=google.subject=assertion.sub
```

The service is the full name of that provider: `https://iam.googleapis.com/projects/NUMBER/locations/global/workloadIdentityPools/builds/providers/plumbline`. Give a role to the subject:

```text
gcloud storage buckets add-iam-policy-binding gs://shop --role=roles/storage.objectAdmin \
  --member=principal://iam.googleapis.com/projects/NUMBER/locations/global/workloadIdentityPools/builds/subject/SUBJECT
```

Google's programs read a file that says where the proof is. It holds no secret, so keep it in the repository:

```text
gcloud iam workload-identity-pools create-cred-config \
  projects/NUMBER/locations/global/workloadIdentityPools/builds/providers/plumbline \
  --credential-source-file=/.step/proofs/GOOGLE_PROOF --output-file=google.json
```

The step then has `prove = { GOOGLE_PROOF = "https://iam.googleapis.com/projects/…" }` and `env = { GOOGLE_APPLICATION_CREDENTIALS = "google.json" }`. It has to reach `*.googleapis.com`. The program `gcloud` itself signs in with `gcloud auth login --cred-file=google.json`.

## Azure

Azure keeps the subject with the application that the workflow should act as. Write this as `credential.json`:

```json
{
  "name": "plumbline",
  "issuer": "ISSUER",
  "subject": "SUBJECT",
  "audiences": ["api://AzureADTokenExchange"]
}
```

```text
az ad app federated-credential create --id APPLICATION --parameters credential.json
```

It can take some minutes until Azure knows it. The service is `api://AzureADTokenExchange`, and the step has `prove = { AZURE_FEDERATED_TOKEN_FILE = "api://AzureADTokenExchange" }` and `AZURE_CLIENT_ID` and `AZURE_TENANT_ID` in `env`. It has to reach `login.microsoftonline.com` and the addresses of what it uses.

## Another service

Any service that accepts OpenID Connect asks for the issuer, the audience and the subject. It finds the rest at the issuer by itself. A proof also names the organization, repository, workflow, branch and target in words, for its log. Do not let anything in because of those names, because someone else can have them later.

## What to know

- A proof lasts 10 minutes. While the step runs, the file has a fresh one. What the cloud gives for it can last longer, as the cloud says.
- It is treated as a [secret](secrets.md): it is hidden in logs, each use is logged, and a run that has worked with something from outside is given none.
- Using a proof is a connection to outside. So do everything that needs one in the same step. A deployment does each of its parts in a run of its own, so each part has its own.
- Whoever can change the code that the step runs can use what the cloud allows. Let in a target with rules, or a protected branch.
