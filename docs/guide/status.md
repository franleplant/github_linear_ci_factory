# Status

Most of Plumbline goes on when one part of it does not work. A page that needs that part says so at its top, with what waits for it. **Status**, under **More**, lists all parts.

```sh
plumbline status get
```

`last_worked` says since when a part has been in trouble. Nothing is lost meanwhile: what waits goes on later, where it was.

If nothing answers at all, the page says that it is not connected and tries again by itself. Whoever runs the installation finds the same at `GET /health` of each server.
