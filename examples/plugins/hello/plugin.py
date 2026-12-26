#!/usr/bin/env python3
"""GenHub 外部插件 · 最简 hello-world 示例。

以插件目录为 cwd 启动，通过 stdout/stdin 与 GenHub 通信（JSON-RPC 2.0，换行分隔）：
  list_tools {}        -> {"tools":[{name,description,parameters}]}
  call_tool {name,args} -> {"content":"..."}
"""
import json
import sys


def list_tools():
    return {
        "tools": [
            {
                "name": "say_hi",
                "description": "说一句 hello（最简示例工具）",
                "parameters": {"type": "object", "properties": {}, "required": []},
            }
        ]
    }


def call_tool(name, args):
    if name == "say_hi":
        return {"content": "hello from GenHub external plugin"}
    return {"content": f"[hello] unknown tool: {name}"}


def main():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        req = json.loads(line)
        method = req.get("method")
        if method == "list_tools":
            result = list_tools()
        elif method == "call_tool":
            result = call_tool(req.get("params", {}).get("name"), req.get("params", {}).get("args", {}))
        else:
            result = {"error": f"unknown method: {method}"}
        sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": req.get("id", 1), "result": result}) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
