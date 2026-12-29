.arm
.syntax unified
.org 0
.set ALT, 0x02001000
.set MOST, 20
record:                     @ was 536854. only r0 to r2 change, as b4
 ldrh r1,[r0]
 bic r1,r1,#0x8000
 sub r1,r1,#0x2000
 ldr r2,=0x172b
 cmp r1,r2
 bhs none
 ldrh r2,[r0,#2]
 ldr r0,=0xa1938c
 ldr r0,[r0,#4]
 cmp r0,#0
 bxeq lr
 bic r2,r2,#0xc000
 sub r2,r2,#1
 cmp r2,#MOST-1          @ none, or how long it is
 ldrlo r0,=ALT
 rsb r1,r1,r1,lsl #4
 add r0,r0,r1,lsl #1
 bx lr
none:
 mov r0,#0
 bx lr
.org 0x80
loose:                      @ was 76a3ec, gives the id of one
 ldrh r1,[r0,#2]
 bic r1,r1,#0xc000
 sub r1,r1,#1
 cmp r1,#MOST-1
 bhs 1f
 push {r3}
 ldrh r1,[r0]
 bic r1,r1,#0x8000
 sub r2,r1,#0x2000
 ldr r3,=0x172b
 cmp r2,r3
 bhs 2f
 sub r3,r2,#0x18
 cmp r3,#0x12
 blo 2f
 ldr r3,=ALT+10
 rsb r2,r2,r2,lsl #4
 ldrb r3,[r3,r2,lsl #1]
 cmp r3,#0x75
 bne 2f
 pop {r3}
 mov r0,r1
 bx lr
2: pop {r3}
1: push {r4,r5,r6,r7,r8,lr}
 ldr pc,=0x76a3f0
.org 0x100
single:                     @ was 6bc000, makes one of it where it is
 ldrh r1,[r0,#2]
 bic r1,r1,#0xc000
 sub r1,r1,#1
 cmp r1,#MOST-1
 bhs 1f
 push {r3}
 ldrh r1,[r0]
 bic r1,r1,#0x8000
 sub r2,r1,#0x2000
 ldr r3,=0x172b
 cmp r2,r3
 bhs 2f
 sub r3,r2,#0x18
 cmp r3,#0x12
 blo 2f
 ldr r3,=ALT+10
 rsb r2,r2,r2,lsl #4
 ldrb r3,[r3,r2,lsl #1]
 cmp r3,#0x75
 bne 2f
 ldrh r1,[r0,#2]
 and r1,r1,#0xc000
 strh r1,[r0,#2]
 pop {r3}
 mov r0,#0
 bx lr
2: pop {r3}
1: push {r4,r5,r6,r7,r8,lr}
 ldr pc,=0x6bc004
.org 0x1a0
long:                       @ was 6ba89c, how long one is: never as little as a count
 ldrh r2,[r0,#2]
 bic r1,r1,#0xc000
 cmp r1,#MOST
 movlo r1,#MOST
 and r2,r2,#0xc000
 orr r1,r1,r2
 strh r1,[r0,#2]
 bx lr
.ltorg
