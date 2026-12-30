---
aliases: [귀환, 집]
symbols:
  - { kind: command, name: /home, anchor: use }
  - { kind: permission, name: camp.home, anchor: permission, when: { audience: operator } }
---

# 거점으로 돌아가기

## 명령어 {#use}

```text
/home
```

:::choice audience
::case player
처음에는 돌아올 곳에 서서 `/sethome`을 입력하세요. 이후 채팅창에 `/home`을 입력하면 그곳으로 이동합니다.
::case operator
## 권한 설정 {#permission}

플레이어 그룹에 `camp.home` 권한을 부여하세요. 서버 콘솔에서는 이동할 캐릭터가 없어 실행할 수 없습니다.
:::
