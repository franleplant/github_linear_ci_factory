# Files

Images, recordings, reports, and downloads are files. A file you upload is seen only by you until you use it, for example in a message. From then on, whoever can read that place can read the file.

## Upload and read

A small file, up to 2 MB, can go through any route as base64.

```sh
FILE=$(plumbline files put note.txt aGVsbG8K --only id)
plumbline files get $FILE
```

A file of any size goes to its own address, with an access token:

```text
curl -H "Authorization: Bearer YOUR_TOKEN" --data-binary @before.mp4 "https://YOUR-SERVER/files/ORGANIZATION?name=before.mp4"
```

The same address with the file's identifier gives it back: `/files/ORGANIZATION/FILE`.

## Discard

A file you have not used anywhere can be removed.

```sh
plumbline files discard $FILE
```
