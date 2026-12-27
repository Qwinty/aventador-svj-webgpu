//! Control cage of the exterior master surface, left half. Points come from the LP 700-4 blueprint
//! where the SVJ shares it, and from a multi-photo camera solve of the SVJ where it does not.

pub const HOOD: &str = "
v hoodC 0 .554 2.276
v hf2 .081 .539 2.290
v hf1 .402 .551 2.191
v hi2 .546 .574 2.149
v hi .558 .607 2.089
v hl .616 .629 2.026
v hs1 .699 .709 1.80
v hs2 .766 .776 1.60
v vO .798 .798 1.453
v vI .607 .7835 1.580
v vR .534 .801 1.483
v cw1 .281 .774 1.572
v cwq .14 .771 1.583
v cwC 0 .770 1.586
v hcC 0 .6625 2.022
v hcq .115 .6525 2.018
v hc1 .362 .6345 2.00
v hdC 0 .7255 1.80
v hdq .128 .7182 1.80
v hd1 .325 .708 1.80
f hood hoodC hf2 hcq hcC
f hood hf2 hf1 hc1 hcq
f hood hcC hcq hdq hdC
f hood hcq hc1 hd1 hdq
f hood hdC hdq cwq cwC
f hood hdq hd1 cw1 cwq
f hood hf1 hi2 hi hc1
f hood hi hl hc1
f hood hl hs1 hc1
f hood hc1 hs1 vI hd1
f hood hs1 hs2 vI
f hood hs2 vO vI
f hood hd1 vI vR cw1
c 35 hf1 hc1 hd1 cw1
c 24 hoodC hcC hdC cwC
";

pub const NOSE: &str = "
v b0 0 .506 2.360
v nC0 0 .3920 2.5190
v di2 .119 .392 2.492
v do2 .432 .414 2.403
# upper slot and the facets at its ends: apex A, top T, middle M, bottom B; inner and outer
v snA .098 .527 2.317
v snT .161 .497 2.350
v snM .1507 .4917 2.3874
v snB .165 .480 2.409
v soA .508 .556 2.194
v soT .412 .5065 2.267
v soM .4410 .5102 2.2923
v soB .419 .493 2.327
v hb .6611 .5158 2.2052
v ho .7713 .5237 2.1201
v hT .8304 .6781 1.8192
v cr3 .6263 .4469 2.2944
v cr4 .8176 .4475 2.1257
v cr5 .935 .500 1.885
v crA .996 .524 1.661
v lp0 0 .3560 2.5200
v lp1 .1165 .3537 2.4935
v lp2 .4240 .3618 2.3680
v lp3 .6200 .3920 2.2720
v inT 0.782 0.403 2.128
v sm1 .8957 .5649 1.863
v bsA .9925 .6058 1.587
# the paint ends over the fin's top edge and under its front edge; behind the fin the corner is black and lies deeper
v sb1 .934 .392 1.862
v sb2 .874 .280 1.928
v sb3 .846 .165 1.985
v a2 .992 .414 1.702
v ca .966 .392 1.714
v cb .914 .372 1.856
v a3 .966 .290 1.722
v a4 .956 .155 1.735
v inO .862 .277 1.980
v inLO .805 .190 2.062
v inLM .655 .192 2.220
v inLI .503 .190 2.3126
v inK .462 .217 2.309
v fgB .493 .163 2.419
v fgT .370 .231 2.381
v fgM .655 .160 2.323
v fgO .805 .165 2.161
f nose hoodC hf2 snA b0
# halfway points, so that no face has a straight corner where a crease runs into a slot
v nCm 0 .4502 2.4438
v snX .1085 .4595 2.4045
v soX .470 .485 2.2985
# and one on the lip between the slot's facets: a crease that ends on an unevenly spaced curve is pulled off its line
v sB2 0.2920 0.4865 2.3680
v dm2 .2790 .4012 2.4572
v lpm .2721 .3547 2.4340
# edge of the lip, solved from four photographs to 2 mm; the folds end above it, on nC0 .. cr3
v ne0 0 .3715 2.5385
v ne1 .1150 .3759 2.5158
v nem .2750 .3852 2.4735
v ne2 .4300 .3975 2.4232
v ne3 .6200 .4192 2.3180
f nose b0 snA snX nCm
f nose nCm snX di2 nC0
f nose hf2 hf1 soT snT snA
f nose snA snT snM
f nose snA snM snX
f nose snM snB di2 snX
f nose hf1 hi2 soA soT
f nose soA soM soT
f nose soA soX soM
f nose soX do2 soB soM
f nose snB sB2 dm2 di2
f nose sB2 soB do2 dm2
f nose soA hi2 hb soX
f nose soX hb cr3 do2
f nose hb ho cr4 ne3 cr3
f nose ho sm1 cr5 cr4
f nose sm1 bsA crA cr5
f nose nC0 di2 ne1 ne0
f nose di2 dm2 nem ne1
f nose dm2 do2 ne2 nem
f nose do2 cr3 ne3 ne2
f nose ne0 ne1 lp1 lp0
f nose ne1 nem lpm lp1
f nose nem ne2 lp2 lpm
f nose ne2 ne3 lp3 lp2
f nose ne3 cr4 inT lp3
f nose cr4 cr5 sb1 inT
f nose cr5 crA a2 sb1
f nose inT sb1 inO
f nose sb1 sb2 inO
f corner sb1 a2 ca cb
f corner cb ca a3 sb2
f corner sb1 cb sb2
f nose inO sb2 sb3 inLO
f corner sb2 a3 a4 sb3
f nose inLO sb3 fgO
f nose inLO fgO fgM inLM
f nose inLM fgM fgB inLI
f nose inLI fgB fgT inK
f slot snT soT soM soB sB2 snB snM
h slot
f lens hi2 hi hl hb
f lens hl hT ho hb
k hi2 hi hT ho hb
n hi2 hi hT ho hb
k hoodC hf2 hf1 ne0 lp0 snA snT snM snB soA soT soM soB
c 6 snT snA
c 8 snA snM
c 3 snB di2
c 4 snA snX di2
c 6 soT soA
c 8 soA soM
c 3 soB do2
c 4 soA soX do2
c 30 hf1 soT
t 14 di2
t 10 do2
c 20 hoodC b0 nCm nC0 ne0 lp0
c 6 ne0 ne1 nem ne2 ne3 cr4 cr5 crA
c 4 ca cb
c 14 sb1 inO
k sb1
";

pub const FENDER: &str = "
g 5 vI vR
c 3 vI vR
e strip
v gO .827 .7915 1.300
v r1 .8664 .7565 1.62
v r2 .8999 .8089 1.39
v r3 .911 .7825 1.25
v r4 .9045 .7527 1.05
v drM .934 .669 .884
v dr1 0.89 0.729 0.816
v dr2 .972 .629 .969
v dE1 .980 .455 .937
v dr3 0.970 0.257 0.914
v S1 .9471 .7207 1.5607
v S2 .9719 .7664 1.36
v S3 .9702 .7373 1.165
v S4 .9669 .6694 1.035
v F1 1.0002 .6773 1.4796
v F2 .9919 .7022 1.35
v F3 .9932 .6807 1.2051
v F4 .9904 .583 1.0708
v F5 .983 .4605 1.0077
v F6 .98 .322 .982
v F7 .993 .258 .985
v qT .845 .787 1.190
v bt1 0.869 0.757 1
v gA .8105 .8025 1.308
v vRO .826 .800 1.358
v vRI .585 .794 1.489
v vRm .640 .801 1.416
f fender hl hs1 hT
f fender hT hs1 hs2 r1
f fender hs2 vO r2 r1
f fender vO vRO r3 r2
f fender vRO gO qT r3
f strip vI vRI vR
f strip vRI vRm vR
f strip vRI vRO gO gA vRm
f fender qT bt1 r4 r3
f fender bt1 dr1 drM r4
f fender hT ho sm1
f fender hT sm1 S1 r1
f fender sm1 bsA F1 S1
f fender r1 S1 S2 r2
f fender r2 S2 S3 r3
f fender r3 S3 S4 r4
f fender r4 S4 dr2 drM
f fender S1 F1 F2 S2
f fender S2 F2 F3 S3
f fender S3 F3 F4 S4
f fender S4 F4 F5 dr2
f fender dr2 F5 F6 dE1
f fender dE1 F6 F7 dr3
f vent vI vO vRO vRI
h vent flush
g 3 gO qT
c 3 gO qT
";
