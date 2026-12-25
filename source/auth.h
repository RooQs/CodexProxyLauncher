#import <Security/Security.h>
#include <curl/curl.h>
#include <poll.h>
#include <sys/socket.h>
#include <unistd.h>
#include <errno.h>
#include <stdatomic.h>
static _Atomic unsigned long long txBytes,rxBytes,failed;
unsigned long long counter(int which){return which==0?txBytes:which==1?rxBytes:failed;}

// Bind each credential to its exact protocol, endpoint and account.
static NSDictionary *keyQuery(const char *key){
    return @{(__bridge id)kSecClass:(__bridge id)kSecClassGenericPassword,
             (__bridge id)kSecAttrService:@"local.rooqs.CodexProxyLauncher.proxy",
             (__bridge id)kSecAttrAccount:@(key)};
}
int storePass(const char *key,const char *pass) {
    @autoreleasepool {
        NSDictionary *query=keyQuery(key);
        NSDictionary *attr=@{(__bridge id)kSecValueData:[NSData dataWithBytes:pass length:strlen(pass)]};
        OSStatus s=SecItemUpdate((__bridge CFDictionaryRef)query,(__bridge CFDictionaryRef)attr);
        if(s!=errSecItemNotFound)return s;
        NSMutableDictionary *d=query.mutableCopy;
        [d addEntriesFromDictionary:attr];
        return SecItemAdd((__bridge CFDictionaryRef)d,NULL);
    }
}
int forgetPass(const char *key){
    @autoreleasepool {
        OSStatus s=SecItemDelete((__bridge CFDictionaryRef)keyQuery(key));
        return s==errSecItemNotFound?0:s;
    }
}
char *readPass(const char *key){
    @autoreleasepool {
        NSMutableDictionary *d=keyQuery(key).mutableCopy;
        d[(__bridge id)kSecReturnData]=@YES;
        CFTypeRef value=NULL;
        if(SecItemCopyMatching((__bridge CFDictionaryRef)d,&value)!=errSecSuccess)return NULL;
        NSData *bytes=CFBridgingRelease(value);
        return strndup(bytes.bytes,bytes.length);
    }
}
int initRelay(void){return curl_global_init(CURL_GLOBAL_DEFAULT);}
static int fullWrite(int fd,const char *data,size_t n){
    while(n){ssize_t r=write(fd,data,n);if(r<=0)return -1;n-=r;data+=r;}
    return 0;
}
// libcurl handles proxy authentication and TLS to HTTPS proxies. The inner
// TLS stream stays opaque between the desktop client and its destination.
void tunnel(int fd,const char *url,const char *proxy,const char *user,const char *pass){
    CURL *h=curl_easy_init();
    if(!h)return;
    curl_socket_t remote;
    char buf[32768],out[32768];size_t offset=0,len=0;
#define SET(k,v) if(curl_easy_setopt(h,k,v)!=CURLE_OK)goto fail
    SET(CURLOPT_URL,url);
    SET(CURLOPT_PROXY,proxy);
    SET(CURLOPT_NOPROXY,"");
    if(*user) SET(CURLOPT_PROXYUSERNAME,user);
    if(*user) SET(CURLOPT_PROXYPASSWORD,pass);
    SET(CURLOPT_HTTPPROXYTUNNEL,1L);
    SET(CURLOPT_CONNECT_ONLY,1L);
    SET(CURLOPT_NOSIGNAL,1L);
    SET(CURLOPT_CONNECTTIMEOUT,20L);
    if(curl_easy_perform(h)!=CURLE_OK || curl_easy_getinfo(h,CURLINFO_ACTIVESOCKET,&remote)!=CURLE_OK || remote==CURL_SOCKET_BAD)goto fail;
    const char *ok="HTTP/1.1 200 Connection Established\r\n\r\n";
    if(fullWrite(fd,ok,strlen(ok)))goto end;
    for(;;){
        size_t n=0;
        CURLcode r=curl_easy_recv(h,buf,sizeof buf,&n);
        if(r==CURLE_OK){
            if(!n||fullWrite(fd,buf,n))break;
            rxBytes+=n;
        }else if(r!=CURLE_AGAIN)break;
        struct pollfd pair[2]={{fd,len?0:POLLIN,0},{remote,POLLIN|(len?POLLOUT:0),0}};
        int ready=poll(pair,2,n?0:300000);
        if(ready<0 && errno==EINTR)continue;
        if(ready<0 || (!ready&&!n))break;
        if(pair[0].revents&POLLIN){
            ssize_t got=read(fd,out,sizeof out);if(got<=0)break;
            offset=0;len=got;
        }else if(pair[0].revents&(POLLHUP|POLLERR|POLLNVAL))break;
        if(len){
            size_t sent=0;
            CURLcode sr=curl_easy_send(h,out+offset,len,&sent);
            if(sr==CURLE_OK){offset+=sent;len-=sent;txBytes+=sent;}
            else if(sr!=CURLE_AGAIN)break;
        }
        if(pair[1].revents&(POLLERR|POLLNVAL))break;
        if((pair[1].revents&POLLHUP)&&!(pair[1].revents&POLLIN)&&!n)break;
    }
    goto end;
fail:
    failed++;
    fullWrite(fd,"HTTP/1.1 502 Bad Gateway\r\n\r\n",28);
end:
    curl_easy_cleanup(h);
#undef SET
}
int probe(const char *url,const char *proxy,const char *user,const char *pass,int timeout){
    CURL *h=curl_easy_init();
    if(!h)return -1;
    curl_easy_setopt(h,CURLOPT_URL,url);
    curl_easy_setopt(h,CURLOPT_PROXY,proxy);
    curl_easy_setopt(h,CURLOPT_NOPROXY,"");
    if(*user){
        curl_easy_setopt(h,CURLOPT_PROXYUSERNAME,user);
        curl_easy_setopt(h,CURLOPT_PROXYPASSWORD,pass);
    }
    curl_easy_setopt(h,CURLOPT_HTTPPROXYTUNNEL,1L);
    curl_easy_setopt(h,CURLOPT_NOSIGNAL,1L);
    curl_easy_setopt(h,CURLOPT_CONNECT_ONLY,1L);
    curl_easy_setopt(h,CURLOPT_TIMEOUT,(long)timeout);
    CURLcode result=curl_easy_perform(h);
    long status=0;
    curl_easy_getinfo(h,CURLINFO_HTTP_CONNECTCODE,&status);
    curl_easy_cleanup(h);
    return status==407?407:(int)result;
}
