---
aliases: [home, return]
symbols:
  - { kind: command, name: /home, anchor: use }
  - { kind: permission, name: camp.home, anchor: permission, when: { audience: operator } }
---

# Return to camp

## Command {#use}

```text
/home
```

:::choice audience
::case player
Stand at your base and enter `/sethome` once. Type `/home` in chat to return.
::case operator
## Permissions {#permission}

Grant `camp.home` to the player group. The server console has no character to move.
:::
