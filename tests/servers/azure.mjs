import {createHmac} from 'crypto';
const key=Buffer.from(process.env.AZURE_STORAGE_KEY,'base64');
for (const [base,path,q] of [[process.env.AZURE_STORAGE_BLOB_ENDPOINT,'reports','restype=container'],[process.env.AZURE_STORAGE_QUEUE_ENDPOINT,'orders','']]) {
  const d=new Date().toUTCString(), v='2021-08-06';
  const s=`PUT\n\n\n\n\n\n\n\n\n\n\n\nx-ms-date:${d}\nx-ms-version:${v}\n/devstoreaccount1/devstoreaccount1/${path}${q?'\n'+q.replace('=',':'):''}`;
  const r=await fetch(`${base}/${path}${q?'?'+q:''}`,{method:'PUT',headers:{'x-ms-date':d,'x-ms-version':v,'content-length':'0',authorization:`SharedKey devstoreaccount1:${createHmac('sha256',key).update(s).digest('base64')}`}});
  console.log('made',path,r.status);
}
