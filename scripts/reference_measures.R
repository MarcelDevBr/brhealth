# Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
# Licensed under the GNU Affero General Public License v3 (AGPLv3)
# or a commercial license agreement directly with the author.
#
# Gera crates/brhealth-core/tests/fixtures/referencia/measures_r.csv, com que os testes comparam os
# cálculos do BRHealth. Uso: Rscript scripts/reference_measures.R PASTA_DOS_PACOTES > arquivo.csv
# Precisa do pacote epitools. Colunas: função, entradas, resultados.
.libPaths(c(commandArgs(TRUE)[1], .libPaths())); library(epitools)
o <- function(f,args,v) { cat(f, paste(args,collapse=";"), paste(sprintf("%.17g",v),collapse=";"), sep=","); cat("\n") }
g <- expand.grid(x=c(0,1,7,15,148),n=c(148,10000)); 
for(i in seq_len(nrow(g))) for(cf in c(.9,.95,.99)) { x<-g$x[i];n<-g$n[i]
 o("wilson",c(x,n,cf),prop.test(x,n,conf.level=cf,correct=FALSE)$conf.int); o("exact",c(x,n,cf),binom.test(x,n,conf.level=cf)$conf.int)}
o("exact",c(786000,1e6,.95),binom.test(786000,1e6)$conf.int)
for(x in c(0,1,5,100,11465,1000000)) for(cf in c(.9,.95,.99)) o("rate",c(x,123456.5,cf),poisson.test(x,123456.5,conf.level=cf)$conf.int)
for(v in list(c(11,800,3,1011),c(0,50,4,60),c(5,10,0,12),c(120,1e5,90,1.1e5),c(4,100,40,1000))) for(cf in c(.9,.95)) {
 r<-poisson.test(v[c(1,3)],v[c(2,4)],conf.level=cf); n<-v[1]+v[3]; p<-v[2]/(v[2]+v[4])
 o("rr_rate",c(v,cf),c(r$estimate,r$conf.int,min(1,2*min(pbinom(v[1],n,p),pbinom(v[1]-1,n,p,lower.tail=FALSE)))))}
for(v in list(c(30,70,10,90),c(178,79,1411,1486),c(7,3,2,12),c(5000,95000,4000,96000))) for(cf in c(.9,.95,.99)) {
 m<-matrix(v,2,byrow=TRUE); y<-c(1,1,0,0); e<-c(1,0,1,0)
 rr<-riskratio.wald(matrix(v[c(4,3,2,1)],2,byrow=TRUE),conf.level=cf)$measure[2,]; or<-oddsratio.wald(matrix(v[c(4,3,2,1)],2,byrow=TRUE),conf.level=cf)$measure[2,]
 # Newcombe a partir dos limites de prop.test
 w1<-prop.test(v[1],v[1]+v[2],conf.level=cf,correct=FALSE)$conf.int; w0<-prop.test(v[3],v[3]+v[4],conf.level=cf,correct=FALSE)$conf.int
 p1<-v[1]/(v[1]+v[2]); p0<-v[3]/(v[3]+v[4]); d<-p1-p0
 nd<-c(d,d-sqrt((p1-w1[1])^2+(w0[2]-p0)^2),d+sqrt((w1[2]-p1)^2+(p0-w0[1])^2))
 # FAp: metodo delta numerico na multinomial, independente da formula de Walter
 f<-function(x) log((x[3]/(x[3]+x[4]))/((x[1]+x[3])/sum(x))); N<-sum(v); gr<-sapply(1:4,function(i){h<-v[i]*1e-5; a<-v;b<-v;a[i]<-a[i]+h;b[i]<-b[i]-h;(f(a)-f(b))/(2*h)})
 se<-sqrt(sum(v*gr^2)-sum(v*gr)^2/N); z<-qnorm(1-(1-cf)/2); q<-f(v)
 o("table",c(v,cf),c(rr,or,nd,1-exp(q),1-exp(q+z*se),1-exp(q-z*se)))}
pop<-c(5000,8000,12000,9000,4000); std<-c(20,25,25,20,10)
for(x in list(c(2,5,9,20,31),c(0,0,0,0,0),c(0,0,1,0,0),c(200,500,900,2000,3100))) for(cf in c(.9,.95)) {
 w<-std/sum(std)/pop; a<-1-cf; r<-sum(w*x);v<-sum(w^2*x);wm<-max(w)
 lo<-if(r>0) v/(2*r)*qchisq(a/2,2*r^2/v) else 0; hi<-(v+wm^2)/(2*(r+wm))*qchisq(1-a/2,2*(r+wm)^2/(v+wm^2))
 if(sum(x)>0){e<-ageadjust.direct(x,pop,stdpop=std,conf.level=cf); stopifnot(all(abs(e[3:4]-c(lo,hi))<1e-12))}
 o("std",c(x,cf),c(r,lo,hi)*1e5)}
