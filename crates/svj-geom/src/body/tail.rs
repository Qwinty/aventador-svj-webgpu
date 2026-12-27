//! Rear of the master cage: engine deck, spoiler lip, lamp band, black panel, ribbon, diffuser.

/// Engine cover: slits, pockets, rib and glass were solved together from five cars (photographs H1, U, V5 and two
/// more film frames), about 2 mm each; docs/areas/rear.md. Three pockets a side, k = 1 to 3 from the front:
/// `yk` edge of the panel over the slit, `sk` front edge of the slat below it, `pk` where the slat has risen to
/// the panel again. Letters: i inner end, b bend, o outer end; e inner end, d bend, c and a outer end.
pub const DECK: &str = "
v y1i .0980 1.0740 -.8535
v y1b .2636 1.0858 -.8466
v y1o .5300 1.0363 -1.0535
v s1i .1337 1.0371 -.8643
v s1b .2640 1.0437 -.8555
v s1o .4914 1.0103 -1.0537
v p1e .1387 1.0319 -1.1065
v p1d .2975 1.0403 -1.1030
v p1c .5054 1.0042 -1.2687
v p1a .5395 1.0092 -1.2390
v y2i .1478 1.0270 -1.1402
v y2b .2849 1.0358 -1.1291
v y2o .5435 0.9916 -1.3398
v s2i .1805 .9907 -1.1468
v s2b .2837 .9947 -1.1386
v s2o .5086 .9616 -1.3325
v p2e .1853 0.9899 -1.3716
v p2d .3129 0.9925 -1.3642
v p2c .5214 0.9523 -1.5291
v p2a .5541 0.9603 -1.4962
v y3i .1942 0.9844 -1.4062
v y3b .3046 0.9867 -1.3959
v y3o .5632 0.9354 -1.6048
v s3i .2070 .9677 -1.4123
v s3b .3030 .9530 -1.4180
v s3o .5249 .9162 -1.5921
v p3c .5450 0.8975 -1.7480
v p3a .5620 0.9033 -1.7280
# crest of the rib beside the window and along the rear edge
v rb0 .0610 1.0900 -.7570
v rb1 .0868 1.0725 -.8600
# rb2, rb3: beside the slits' ends p1e, p2e. The fold turns there; one face across that turn lies over itself
v rb2 .1304 1.0374 -1.1065
v rb3 .1732 .9952 -1.3716
v rb4 .2003 .9676 -1.5205
v rb5 .2500 .9596 -1.5632
v rb6 .5180 .8980 -1.7700
v rb7 .5450 .8680 -1.9258
v rbf 0 1.0910 -.7570
# its foot: rim of the window's frame, rear edge
v kf0 0 1.0630 -.8350
v kf1 .0551 1.0586 -.8779
v ks .0640 1.0555 -.9200
v kr2 .1210 1.0030 -1.2250
v kt .1725 .9625 -1.5050
v kr1 .1826 .9540 -1.5503
v y3e 0.2450 0.9408 -1.6035
v ye .5050 .8860 -1.8250
# the glass, a plane that falls 11.7 degrees; at the back 50 mm below the rib
v g0 0 1.0495 -.8500
v g1 .0444 1.0415 -.8894
v gs .0476 1.0362 -.9150
v g4 .0825 .9720 -1.2250
v g5 0 .9720 -1.2250
v gt .1145 .9127 -1.5110
v g2 .1187 .9053 -1.5470
v gr .0350 .8937 -1.6030
v g3 0 .8937 -1.6030
v kr3 0 .9050 -1.6600
# the lid begins at the seam of the roof
f deck rfC rfK rb0 rbf
f deck rfK y1b y1i rb1 rb0
f deck rfK bT bR1 dh2
f deck rfK dh2 y1b
f deck dh2 dh y1o y1b
# without dh the panel sank by 16 mm in front of the first slit
v dh .5460 1.0600 -.9140
v dh2 .4900 1.0690 -.8300
w 8 dh dh2
f deck bR1 scI dh dh2
f deck dh scI scE y1o
# the lid keeps its distance across the tip of the scoop
f tipgap bR1 sfT scI
h tipgap
f deck rbf rb0 kf1 kf0
f deck rb0 rb1 ks kf1
f deck rb1 rb2 kr2 ks
f deck rb2 rb3 kt kr2
f deck rb3 rb4 kr1 kt
f deck rb4 rb5 y3e kr1
f deck rb5 rb6 ye y3e
f deck rb6 rb7 P2 ye
f deck rb1 y1i p1e rb2
f deck rb2 p1e y2i p2e rb3
f deck rb3 p2e y3i rb4
f deck p1e p1f p1d y2b y2i
f deck p1d p1c y2o y2b
f deck p2e p2f p2d y3b y3i
f deck p2d p2c y3o y3b
f deck s1i s1b p1d p1f
f deck s1b s1o p1c p1d
f deck s1o p1a p1c
f deck y1o p1a s1o
f deck y1i s1i p1f p1e
f deck s2i s2b p2d p2f
f deck s2b s2o p2c p2d
f deck s2o p2a p2c
f deck y2o p2a s2o
f deck y2i s2i p2f p2e
f deck s3i s3b rb5 rb4
f deck s3b s3o p3c rb6 rb5
f deck s3o p3a p3c
f deck y3o p3a s3o
f deck y3i s3i rb4
f louvre y1i y1b s1b s1i
f louvre y1b y1o s1o s1b
f louvre y2i y2b s2b s2i
f louvre y2b y2o s2o s2b
f louvre y3i y3b s3b s3i
f louvre y3b y3o s3o s3b
h louvre
v dq1 .660 .905 -1.760
# the strip outside the slits
# the inner walls of the pockets end 7 mm wide, flush with the land: as needles the net folded over there
v p1f 0.1457 1.0323 -1.1063
v p2f 0.1923 0.9900 -1.3712
v dw1 .5655 1.0062 -1.2700
v dw2 .5880 0.9590 -1.5150
f deck y1o scE dw1 p1a
f deck scE dkA dw2 dw1
f deck p1a dw1 y2o p1c
f deck y2o dw1 dw2 p2a
f deck p2a dw2 y3o p2c
f deck y3o dw2 dkA dq1 p3a
f deck p3a dq1 rb7 rb6 p3c
f deck dkA dkB dkC dq1
f deck dq1 dkC rb7
f frame kf0 kf1 g1 g0
f frame kf1 ks gs g1
f frame ks kr2 g4 gs
f frame kr2 kt gt g4
f frame kt kr1 g2 gt
f frame g3 gr g2 kr1 kr3
f dkglass g0 g1 gs
f dkglass g0 gs g4 g5
f dkglass g5 g4 gt gr g3
f dkglass gt g2 gr
c 4 y1i p1e
c 4 y2i p2e
c 4 y3i rb4
# the fold between slit wall and rib runs on across the lip (both purple cars): broken off at the slits' ends, the lip sank in there
c 3 p1e y2i
c 3 p2e y3i
c 4 s1i p1f
c 4 s2i p2f
c 4 s3i rb4
c 4 y1o p1a s1o p1c
c 4 y2o p2a s2o p2c
c 4 y3o p3a s3o p3c
c 6 p1e p1f p1d p1c p1a
c 6 p2e p2f p2d p2c p2a
c 6 rb6 p3c p3a
# the fold of each pocket runs on across the lip to the corner of the next slit (V5, H1); without it the lip bulged
c 8 s1b p1d y2b
c 8 s2b p2d y3b
c 5 rb0 rb1 rb2 rb3 rb4 rb5 rb6 rb7
# the painted band of the two-coloured car runs to a point in front of the window
c 5 rb0 kf1
c 5 kr1 rb4
c 5 ye rb6
# pocket walls run out to nothing here: a full fillet would fold over
t .4 p1e
t .4 p2e
t .4 rb4
t .4 p1f
t .4 p2f
t .4 y1i
t .4 y2i
t .4 y3i
t .4 s1i
t .4 s2i
t .4 s3i
t .4 kr1
t .8 p1a
t .8 p1c
t .8 p2a
t .8 p2c
t .8 p3a
t .8 p3c
t .8 y1o
t .8 y2o
t .8 y3o
t .8 s1o
t .8 s2o
t .8 s3o
g 3.5 P2 rb7
# the rib falls steeply here; without this edge it would draw the lip down with it
c 1 P2 rb7
k y1i y1b y1o s1i s1b s1o p1e p1d p1c p1a
k y2i y2b y2o s2i s2b s2o p2e p2d p2c p2a
k y3i y3b y3o s3i s3b s3o p3c p3a rb4 rb6
k p1f p2f
k ks gs kt gt kf1 g1 g2 g0 g3 gr kr1 ye P2
r kr2 g4 rb1 rb2 rb3 rb5 y3e
e frame
# the lid tips up at the seam of the roof
g 4.5 rfC rfK bT
# room for the lid beside the steep rim of the scoop
g 5 bT bR1
g 10 bR1 scI
g 7.5 scI scE
# the scoop falls away steeply here; without this edge the lid would bulge into it
c 1 bR1 scI scE
g 8 scE dkA dkB
c 1 scE dkA dkB
z 5 dkglass
";

pub const TAIL: &str = "
v lc0 0 .8900 -1.7400
# front edge of the lip from six photographs, 3 mm in height: level before the outlets, its corner where the fin's foot ends
v P1 .1635 .8832 -1.7670
v P2 0.523 0.867 -1.931
# upper edge of the lip from six photographs, 1 to 5 mm
v L0 0 .880 -2.262
v L1 .350 .875 -2.246
v L2 .550 .862 -2.202
v L2c .600 .8552 -2.178
v L2b .720 .833 -2.100
f lip lc0 P1 L1 L0
f lip P1 P2 L2 L1
# the short edge at the end of the rib has a strip of its own
f lip P2 rb7 L2c L2
f lip rb7 dkC L2b L2c
f lip dkC tlA L2b
v u0 0 .809 -2.210
v lt .367 .799 -2.182
v lm .540 .804 -2.150
v lm2 .710 .800 -2.092
f lip L0 L1 lt u0
f lip L1 L2 lm lt
f lip L2 L2c L2b lm2 lm
f lip L2b tlA lm2
c 5 L0 L1 L2 L2c L2b tlA
v li .371 .773 -2.180
v li2 .532 .712 -2.150
v lx .705 .708 -2.076
f tlamp tlA lm2 lx tl2
f tlamp lm2 lm li2 lx
f tlamp lm lt li li2
k lt li li2 tl2 P1 P2
# the painted frame, solved from five photographs (1 mm): straight legs, corners of 100 mm radius above, 65 to 70 below
v O0 0.000 0.7270 -2.1900
v Oi 0.1900 0.7274 -2.1840
v O1 0.2750 0.7236 -2.1667
v On 0.3220 0.7157 -2.1449
v Oa 0.3720 0.6897 -2.1323
v Om 0.4650 0.6255 -2.1127
v Ob 0.5550 0.5619 -2.0896
v O2 0.6020 0.5346 -2.0756
v Oc 0.6500 0.5261 -2.0554
v Od 0.7550 0.5133 -1.9888
v O3 0.875 0.5090 -1.9360
v R0 0.000 0.7160 -2.2130
v Ri 0.1900 0.7243 -2.2238
v R1 0.2750 0.7196 -2.2019
v Rn 0.3220 0.7095 -2.1919
v Ra 0.3650 0.6850 -2.1956
v Rm 0.4600 0.6173 -2.2105
v Rb 0.5600 0.5455 -2.2254
v R2 0.6020 0.5228 -2.2304
v Rc 0.6450 0.5185 -2.2155
v Rd 0.7550 0.5104 -2.1522
v R3 0.891 0.4980 -2.0420
v bp .476 .6646 -2.118
v by .705 .690 -2.052
n Oi O1 On Oa Om Ob O2 Oc Od Ri R1 Rn Ra Rm Rb R2 Rc Rd
# every point of the frame needs an edge into its neighbour: in the middle of a side the net has no normal there
f tblack u0 lt Oi O0
f tblack lt li O1 Oi
f tblack li On O1
f tblack li li2 Oa On
f tblack li2 bp Oa
f tblack li2 lx by bp
f tblack lx tl2 by
f svent tl2 by bp Oa Om Ob O2 Oc Od O3 bmA
h svent
f ribbon O0 Oi Ri R0
f ribbon Oi O1 R1 Ri
f ribbon O1 On Rn R1
f ribbon On Oa Ra Rn
f ribbon Oa Om Rm Ra
f ribbon Om Ob Rb Rm
f ribbon Ob O2 R2 Rb
f ribbon O2 Oc Rc R2
f ribbon Oc Od Rd Rc
f ribbon Od O3 R3 Rd
f ribbon O3 bmA R3
k R3 O3 bp
v cfA .968 .283 -1.741
v cfC .897 .467 -2.031
f rcorner bmA bmB cfA cfC R3
k cfA cfC
v M0 0.000 0.527 -2.172
v M1 0.420 0.524 -2.118
v T0 0.000 0.509 -2.350
v T1 0.350 0.507 -2.322
v T2 0.620 0.502 -2.248
v T3 0.800 0.473 -2.112
# the shelf passes under the frame: they share no edge, or each would bend the other
v sh2 0.590 0.5215 -2.1000
v shd 0.755 0.4995 -2.1440
f rmesh R0 Ri R1 Rn Ra Rm Rb R2 sh2 M1 M0
f rmesh R2 Rc Rd shd sh2
f rmesh Rd R3 shd
h rmesh
f diff M0 M1 T1 T0
f diff M1 sh2 T2 T1
f diff sh2 shd T3 T2
f diff shd R3 T3
f diff R3 cfC T3
v f0 0.000 0.437 -2.320
v f1 0.350 0.435 -2.292
v f2 0.610 0.430 -2.220
v f3 0.785 0.408 -2.092
f diff T0 T1 f1 f0
f diff T1 T2 f2 f1
f diff T2 T3 f3 f2
v cfB 0.965 0.165 -1.722
v s1 0.915 0.250 -1.940
f diff cfC cfA cfB s1
f diff cfC s1 f3 T3
v U0 0 .150 -1.780
v U1 .350 .150 -1.780
v U2 .640 .150 -1.780
f diff f0 f1 U1 U0
f diff f1 f2 U2 U1
f diff f2 f3 s1 U2
f diff s1 cfB U2
j 3 tblack
e tlamp ribbon rcorner diff
# six photographs: the light line on the rim is 4 to 6 mm wide, a roll of 5 mm (size 4 gave 3.2)
c 6.3 T0 T1 T2 T3 cfC
c 6 f0 f1 f2 f3 s1 cfB
k cfB U2 M0 T0
";
