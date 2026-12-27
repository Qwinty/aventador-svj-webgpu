//! Roof, pillars and glass of the master cage.

pub const ROOF: &str = "
v wsTC 0 1.091 0.53
v rw1 .400 1.0885 .510
v wsT .584 1.0690 .490
v rc1 0 1.124 .15
v rc2 0 1.129 -.20
v rc3 0 1.121 -.40
v rfC 0 1.105 -.627
v rr1 .372 1.130 .15
v rr2 .345 1.136 -.20
v rr3 .315 1.129 -.39
v rfK .295 1.117 -.555
v re1 .550 1.112 .15
v re2 .544 1.117 -.20
v re3 .545 1.107 -.40
v ap1i .720 .9165 1.0
v ap1o .785 .872 1.0
v ap2i .653 1.0135 .715
v ap2o .715 .963 .745
v ap3o .655 1.032 .500
v cr1o .624 1.071 .15
v cr2o .616 1.078 -.20
v cr3o .626 1.068 -.40
v qgT .637 1.040 -.470
f roof gA gO qT ap1o ap1i
f roof ap1i ap1o ap2o ap2i
f roof ap2i ap2o ap3o wsT
f roof wsT ap3o cr1o re1
f roof re1 cr1o cr2o re2
f roof re2 cr2o cr3o re3
f roof re3 cr3o bD bT
f roof wsTC rw1 rr1 rc1
f roof rw1 wsT re1 rr1
f roof rc1 rr1 rr2 rc2
f roof rr1 re1 re2 rr2
f roof rc2 rr2 rr3 rc3
f roof rr2 re2 re3 rr3
f roof rc3 rr3 rfK rfC
f roof rr3 re3 bT rfK
c 40 rw1 rr1 rr2 rr3 rfK
k wsT gA qT bT bD
# the rear edge runs straight from the forks of the engine cover to a kink in the middle
k rfC
r cr3o
";

pub const GLASS: &str = "
v gb0 0 .783 1.520
v gb2 .300 .786 1.490
v gb3 .560 .793 1.415
f cowl cwC cwq gb0
f cowl cwq cw1 gb2 gb0
f cowl cw1 vR gb3 gb2
f strip vR vRm gb3
f strip vRm gA gb3
v w10 0 .953 1.0
v w12 .330 .944 1.0
v w13 .560 .932 1.0
v w20 0 1.043 .720
v w22 .320 1.034 .720
v w23 .518 1.0215 .728
f ws gb0 gb2 w12 w10
f ws gb2 gb3 w13 w12
f ws gb3 gA ap1i w13
f ws w10 w12 w22 w20
f ws w12 w13 w23 w22
f ws w13 ap1i ap2i w23
f ws w20 w22 rw1 wsTC
f ws w22 w23 wsT rw1
f ws w23 ap2i wsT
f qlight qT bt1 ap1o
f qlight bt1 dr1 ap2o ap1o
f dglass dr1 b1 ap3o ap2o
f dglass b1 b2 cr1o ap3o
f dglass b2 b3 cr2o cr1o
f qglass b3 dr6 cr3o cr2o
f qglass dr6 B1 qgT cr3o
f cquart cr3o qgT bD
v sX .650 .985 -.740
f cquart qgT B1 B2 sX bD
e cowl cquart
z 7 ws
z 10 qlight
z 12 dglass
z 12 qglass
s 24 qT ap1o ap2o ap3o cr1o cr2o cr3o
# the roof runs straight on from the upper edge of the rubber, which ends in a point at the seam
l 9.5 roof cr3o bD
k gb0 B1 qgT
";
