# Origin of files

Every file that a step keeps comes with a signed statement of where it came from: the code, the step, the image and the machine that made it.

## Ask where a file came from

Ask by the SHA-256 of the file, so it works for a copy from anywhere. The answer is empty if no step here made exactly this file.

```sh
HASH=$(printf %s "the contents of the file" | openssl dgst -sha256 -r | cut -d " " -f 1)
plumbline origin find $HASH
```

The statement stays when the file itself is gone.

## Check it without Plumbline

The statements are in the in-toto format, in a DSSE envelope, which common tools can read. Get the public keys once and keep them.

```sh
plumbline origin keys
```

The first key is the one in use. The others signed earlier statements.
