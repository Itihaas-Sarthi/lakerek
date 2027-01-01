// a stand-in for the address Amazon's Lambda gives a program
import http from 'http'; import {spawn} from 'child_process';
const url2=(m,p,q='',body,extra={})=>({version:'2.0',rawPath:p,rawQueryString:q,headers:{'content-type':'application/json'},cookies:['a=b','c=d'],requestContext:{http:{method:m,path:p,sourceIp:'9.8.7.6'}},body,...extra});
const want=[
 ['function url',url2('GET','/hi','name=S%26m'),r=>r.statusCode===200&&/^"?hello S&m req-1/.test(r.body)&&r.cookies[0].startsWith('seen=yes')],
 ['base64 body',url2('POST','/items','',Buffer.from('{"x":"é"}').toString('base64'),{isBase64Encoded:true}),r=>r.statusCode===200&&r.body.includes('é')],
 ['old gateway',{httpMethod:'GET',path:'/hi',queryStringParameters:{name:'O K'},headers:{},requestContext:{identity:{sourceIp:'1.1.1.1'}}},r=>r.statusCode===200&&/hello O K/.test(r.body)&&r.multiValueHeaders['Set-Cookie'].length===1],
 ['nothing there',url2('GET','/nope'),r=>r.statusCode===404],
 ['health',url2('GET','/health'),r=>r.statusCode===200],
 ['queue job',{Records:[{body:'fine'}]},r=>r==='did it'],
 ['bad job',{Records:[{body:'bad'}]},(r,e)=>e&&/this job is bad/.test(r.errorMessage)]];
let i=0,bad=0; const p=http.createServer(async(q,r)=>{let b='';for await(const c of q)b+=c;
 if(q.url.endsWith('/next')){ if(i>=want.length){console.log(bad?`${bad} WRONG`:'ALL OK');child.kill();process.exit(bad?1:0);} r.writeHead(200,{'Lambda-Runtime-Aws-Request-Id':'req-'+(i+1)}); const t=JSON.stringify(want[i][1]); r.write(t.slice(0,20)); return r.end(t.slice(20)); }
 const w=want[i++]; let j; try{j=JSON.parse(b)}catch{j=b} const good=w[2](j,q.url.endsWith('/error')); if(!good)bad++; console.log(good?'ok ':'WRONG',w[0],good?'':b.slice(0,300)); r.writeHead(202); r.end('{}');});
let child; p.listen(4993,'127.0.0.1',()=>{child=spawn(process.argv[2],[],{env:{...process.env,AWS_LAMBDA_RUNTIME_API:'127.0.0.1:4993',LAKEREK_SERVER:'everyone'},stdio:'inherit'});}); setTimeout(()=>{console.log('too slow');child.kill();process.exit(1)},15000);
