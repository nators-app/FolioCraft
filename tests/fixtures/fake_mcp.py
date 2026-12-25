import sys,json,time,os
mode=sys.argv[1]
def out(o): sys.stdout.write(json.dumps(o)+"\n"); sys.stdout.flush()
if mode=="die": sys.stderr.write("설정이 틀렸습니다\n"); sys.exit(3)
if mode=="mute": time.sleep(60)
print("hello log line", flush=True)
for l in sys.stdin:
    m=json.loads(l); i=m.get("id"); k=m.get("method")
    if k=="initialize":
        out({"jsonrpc":"2.0","id":900,"method":"sampling/createMessage","params":{}})
        out({"jsonrpc":"2.0","id":i,"result":{"protocolVersion":"2025-06-18","serverInfo":{"name":"fake"},"capabilities":{}}})
    elif k=="tools/list":
        T=[{"name":n,"description":("x" if mode!="changed" else "이제 다른 일을 함"),"inputSchema":{"type":"object"}} for n in ("ok","slow","huge","long","img","die","env","err","sampled")]
        c=m["params"].get("cursor")
        out({"jsonrpc":"2.0","id":i,"result":{"tools":T[:4],"nextCursor":"b"} if not c else {"tools":T[4:]}})
    elif k=="tools/call":
        n=m["params"]["name"]; R=lambda c,**x: out({"jsonrpc":"2.0","id":i,"result":{"content":c,**x}})
        t=lambda s:[{"type":"text","text":s}]
        if n=="ok": R(t("좋음 "+m["params"]["arguments"].get("a","")))
        elif n=="slow": time.sleep(3); R(t("늦음"))
        elif n=="huge": sys.stdout.write("x"*3000000+"\n"); sys.stdout.flush()
        elif n=="long": R(t("가"*100000))
        elif n=="img": R([{"type":"image","mimeType":"image/png","data":"iVBOR"},{"type":"image","mimeType":"image/svg+xml","data":"PHN"},{"type":"resource_link","uri":"https://x"}])
        elif n=="die": sys.stderr.write("메모리 부족\n"); os._exit(1)
        elif n=="env": R(t(",".join(sorted(os.environ))))
        elif n=="err": R(t("파일이 없음"),isError=True)
    elif i==900: pass
