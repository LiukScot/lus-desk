# 0004. The editing session travels in a header, not in a cookie

Date: 2026-12-19. Status: accepted.

A browser sends a cookie to every port of the same host name. On a home server
the other services have that same name, so each one they opened received the
session of Lu's Desk. A compromised one could repeat it and change the desk: the
`Origin` check does not stop a program, which writes the `Origin` it likes.

The answer to the password now contains the session. The page keeps it in
`localStorage`, which a browser separates by port, and sends it in the
`X-Lus-Desk-Session` header. The `Origin` check stays, as a second barrier.

The cost: a script running inside the page could read the session, and a cookie
could be hidden from it. The content policy allows only the scripts of Lu's Desk,
and a script inside the page could already save through a cookie.

Rejected:

- The cookie with a different name or path: the other ports still receive it.
- `sessionStorage`: each new tab would ask for the password again.
- The `Authorization` header: a proxy with its own password uses it, and the page
  would replace that password with the session.
