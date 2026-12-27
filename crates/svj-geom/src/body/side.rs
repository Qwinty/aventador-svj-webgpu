//! Flank of the master cage: door, rocker, intake duct, blade, rear haunch, flying buttress, scoop.

pub const DOOR: &str = "
v b1 0.854 0.765 0.55
v b2 .800 .810 .15
v b3 0.773 0.838 -0.18
v dr6 .765 .853 -.272
v c1 .970 .682 .60
v c2 .962 .735 .18
v c3 .954 .768 -.08
v dr5 .945 .803 -.352
v m1 .957 .470 .60
v m2 .938 .505 .18
v m3 .928 .530 -.03
v h0 .9485 .7245 -.024
v h1 .9500 .743 -.048
v h2 .9437 .762 -.239
v h3 .9396 .7465 -.261
v h4 .9365 .7265 -.247
v h5 .9448 .7085 -.056
v dRa .901 .700 -.2965
v dRm .896 .550 -.244
v dRb .8905 .450 -.210
v l1 0.955 0.290 0.600
v l2 0.938 0.325 0.200
v l3 0.912 0.344 -0.030
v lcR .883 .360 -.1745
v d1 0.972 0.266 0.600
v d2 0.972 0.278 0.200
v d3 0.9715 0.285 -0.030
v dr4 0.9745 0.294 -0.160
f door dr1 drM b1
f door drM dr2 c1 b1
f door b1 c1 c2 b2
f door b2 c2 c3 b3
f door b3 c3 dr5 dr6
f door dr2 dE1 m1 c1
f door c1 m1 m2 c2
f door c2 c3 h1
f door c3 dr5 h2 h1
f door dr5 dRa h3 h2
f door dRa dRm m3 h4 h3
f door m3 h5 h4
f door m3 m2 h0 h5
f door m2 c2 h0
f door c2 h1 h0
f handle h0 h1 h2 h3 h4 h5
h handle flush
f door dE1 dr3 l1 m1
f door m1 l1 l2 m2
f door m2 l2 l3 m3
f door m3 l3 lcR dRb
f door m3 dRb dRm
f door dr3 d1 l1
f door l1 d1 d2 l2
f door l2 d2 d3 l3
f door l3 d3 dr4 lcR
c 14 dr2 c1 c2 c3 dr5
c 30 dr3 l1 l2 l3 lcR
k h0 h1 h2 h3 h4 h5 dr5 dr2 dr4 dr3 lcR
r drM
# the door's crease corner leads when it swings up
g 5.5 dr1 drM
g 7.5 drM dr2
g 5.5 dr2 dE1
g 5 dRb lcR dr4
c 1 dRb lcR dr4
";

pub const ROCKER: &str = "
v q1 .9840 .304 -.234
v q2 1.046 .364 -.492
v q3 1.034 .562 -.768
v q4 1.031 .590 -.950
v q5 1.028 .335 -.815
v q6 1.008 .190 -.930
v rk0 .985 .150 .985
v rk1 .985 .147 .913
v rk2 .985 .147 .60
v rk3 .985 .147 .20
v rk4 .985 .147 -.03
v rk5 .985 .147 -.157
v rk6 .985 .147 -.42
v rk7 .992 .150 -.72
v rk8 .992 .165 -.935
v ro1 1.012 .240 -.550
f rocker F7 dr3 rk1 rk0
g 5 dr3 d1 d2 d3 dr4
c 1 dr3 d1 d2 d3 dr4
f rocker dr3 d1 rk2 rk1
f rocker d1 d2 rk3 rk2
f rocker d2 d3 rk4 rk3
f rocker d3 dr4 rk5 rk4
f rocker dr4 q1 rk6 rk5
f rocker q1 q2 ro1 rk6
f rocker q2 q3 q5 ro1
f rocker q3 q4 q5
f rocker ro1 q5 q6 rk7
f rocker rk6 ro1 rk7
f rocker rk7 q6 rk8
k q3 q4 q5 q6 rk8 rk0 F7
v ar1 1.024 .450 -.978
v ar2 1.014 .330 -.968
v ar3 1.002 .200 -.976
f rvent q4 ikR ar1
f rvent q4 ar1 ar2 q5
f rvent q5 ar2 ar3 q6
k ikR
# intake blade and duct
v V1 .968 .755 -.594
v V2 1.020 .604 -.672
v V3 1.046 .482 -.550
v V4 1.042 .374 -.412
v ikU 1.01 0.6900 -0.8200
v ikR 1.0263 0.6150 -1.0500
v V2b 1.023 .6095 -.861
f blade V1 V2 V2b ikU
f blade ikU V2b ikR
f blade V2 q3 q4 V2b
f blade V2b q4 ikR
f blade V2 V3 q2 q3
f blade V3 V4 q2
f blade V4 q1 q2
c 4 V1 V2 V3 V4 q1
c 6 V2 V2b ikR
k V1 V2 q1 q4
# the opening of the duct, solved from eight photographs: upright edge to 15 mm, floor to 3 mm
v n1 .657 .765 -.887
v n2 .680 .560 -.739
v n3 .704 .345 -.583
v n3b .755 .301 -.508
v n4 .985 .302 -.436
v n5 .985 .600 -.668
v n6 .930 .745 -.765
# the floor runs on under the blade
v fl 1.020 .302 -.412
f mouth dr5 dRa n1
f mouth dRa dRm n2 n1
f mouth dRm dRb n3 n2
v fm .915 .318 -.310
f mouth dRb lcR n3b n3
f mouth lcR dr4 q1 fm
f mouth fm q1 fl n4
f mouth lcR fm n4 n3b
f duct dr5 n1 n6 V1
f duct V1 n6 n5 V2
f duct V2 n5 V3
f duct V3 n5 n4 fl V4
f duct V4 fl q1
f radmesh n1 n2 n3 n3b n4 n5 n6
h radmesh
e duct mouth rvent
# the bend of the door runs on between wall and floor; without it all highlights meet in the corner at the gap
c 30 lcR n3b
c 2 dr5 n1
c 2 q1 fl n4
# hardly any rounding in the narrow tip, or it reaches far over both sides
t .3 q1
j 2 blade
k n1 n4 n5 n6
";

pub const HAUNCH: &str = "
v B1 0.7 0.8945 -0.553
v B2 .735 .896 -.740
v bLow 0.8440 0.8959 -0.9170
v bR2 0.8260 0.9139 -1.1580
v Bk4 0.7886 0.9127 -1.3500
v Bk5 0.7575 0.9060 -1.5300
v dkB 0.7305 0.8912 -1.7066
v dkC 0.7020 0.8815 -1.8890
v tlA 0.8512 0.7970 -2.0100
v e1 .957 .834 -.594
v e2 0.9646 0.8582 -0.8200
v e3 0.9615 0.8693 -1.0460
v e4 0.9511 0.8642 -1.2000
v e5 0.9382 0.8582 -1.3800
v e6 0.9175 0.8453 -1.5587
v e7 0.8937 0.8229 -1.7592
v t1 1.0016 0.7591 -1.0774
v t2 1.0023 0.7819 -1.2172
v t3 1.0046 0.7907 -1.3699
v t4 0.9976 0.7756 -1.5368
v G1 1.0239 0.6759 -1.1351
v G2 1.0184 0.7230 -1.2409
v G3 1.0146 0.7334 -1.3500
v G4 1.0136 0.7162 -1.4891
v G5 1.0069 0.6680 -1.6132
v G6 0.9954 0.5824 -1.6698
v G7 0.9897 0.4850 -1.7168
v bmB 0.9825 0.4210 -1.7380
v hk0 1.0023 0.7123 -1.6250
v hk1 0.9871 0.7305 -1.7150
v hk2 0.9359 0.7629 -1.8500
v vm1 0.9479 0.6050 -1.7900
v vm2 0.9094 0.6220 -1.9000
v tl2 0.866 0.704 -1.966
v bmA 0.914 0.531 -1.917
f haunch dr6 dr5 e1 B1
f haunch B1 e1 e2 B2
f haunch B2 e2 e3 bLow
f haunch bLow e3 e4 bR2
f haunch bR2 e4 e5 Bk4
f haunch Bk4 e5 e6 Bk5
f haunch Bk5 e6 e7 dkB
f haunch dkB e7 tlA dkC
f haunch dr5 V1 e1
f haunch e1 V1 ikU e2
f haunch e2 ikU t1 e3
f haunch ikU ikR G1 t1
f haunch e3 t1 t2 e4
f haunch t1 G1 G2 t2
f haunch e4 t2 t3 e5
f haunch t2 G2 G3 t3
f haunch e5 t3 t4 e6
f haunch t3 G3 G4 t4
f haunch e6 t4 hk0 hk1 e7
f haunch t4 G4 G5 hk0
f haunch e7 hk1 hk2
f haunch e7 hk2 tlA
f haunch hk1 hk0 G5 G6 vm1
f haunch vm1 G6 G7
f haunch vm1 G7 bmB
f haunch hk2 hk1 vm1 vm2
f haunch tlA hk2 vm2 tl2
f haunch vm2 vm1 bmB bmA
f haunch tl2 vm2 bmA
c 14 dr5 e1 e2 e3 e4 e5
c 8 tlA hk2 hk1 hk0
# it opens towards the arch: sharp at the tail lamp, about 25 mm wide at hk1, gone at hk0 (O2 R1 V9)
t 60 hk1
t 200 hk0
m hk0
k tlA bmB bmA dkC
r e1 dkB bR2
w 20 e6 e7 t1 t2 t3 t4
";

pub const BUTTRESS: &str = "
v bD .636 1.061 -.555
v bT .552 1.084 -.687
v bR1 0.562 1.071 -0.775
v bmf .746 .985 -.735
v bmr .704 .997 -.975
f butt bD bT bR1 bmr bmf
f butt bmf bmr bR2 bLow
k bD bT bR1 bLow
c 4 bT bR1
c 4 bLow bR2
# scT dkA dkB scK lie in one plane, scK bR2 Bk4 Bk5 dkB in another
v scT 0.6080 1.0640 -1.0300
v scK 0.7743 0.9744 -1.2583
v dkA 0.6165 0.9409 -1.5994
f scoop scT dkA dkB scK
# its inner facet: folded at the corner of the mouth, it runs forward to the buttress along the engine cover (V5 Y H1 R1 G U)
v scI .5630 1.0685 -.8300
v scE .5740 1.0535 -1.0300
f scoop scI scE scT
f scoop scT scE dkA
f scoop scK bR2 Bk4
f scoop scK Bk4 Bk5
f scoop scK Bk5 dkB
e scoop sfloor
c 3 scK dkB
c 4 scT dkA
k scT scK dkA dkB scI
v sf1 .635 .999 -1.077
v sf2 .795 .905 -1.250
v sfB .816 .9095 -1.146
f sfloor bR1 sfB sf2 sf1
# ends under the inner facet
v sfT .5890 1.0530 -1.0350
v sfI .5700 1.0615 -.8700
f sfloor bR1 sf1 sfT sfI
c 3 bR1 sf1
k sf1 sf2 sfT sfI
";
