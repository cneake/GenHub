#!/usr/bin/env python3
"""GenHub 外部插件示例（Phase 4 B）。

以插件目录为 cwd 启动，通过 stdout/stdin 与 GenHub 通信：
- 读取一行 JSON-RPC 2.0 请求（换行分隔）
- 写回一行 JSON-RPC 响应

支持方法：
  list_tools {} -> {"tools":[{name,description,parameters}]}
  call_tool {"name","args"} -> {"content":"..."}
"""
import json
import sys


def list_tools():
    return {
        "tools": [
            {
                "name": "demo_hello",
                "description": "向指定名字问好（示例工具）",
                "parameters": {
                    "type": "object",
                    "properties": {"name": {"type": "string", "description": "被问候的人"}},
                    "required": ["name"],
                },
            }
        ]
    }


def call_tool(name, args):
    if name == "demo_hello":
        who = (args or {}).get("name", "world")
        return {"content": f"hello {who} from GenHub external plugin (demo)"}
    return {"content": f"[demo] unknown tool: {name}"}


def main():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except Exception as e:
            sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": None, "error": str(e)}) + "\n")
            sys.stdout.flush()
            continue
        method = req.get("method")
        params = req.get("params", {}) or {}
        if method == "list_tools":
            result = list_tools()
        elif method == "call_tool":
            result = call_tool(params.get("name"), params.get("args", {}))
        else:
            result = {"error": f"unknown method: {method}"}
        resp = {"jsonrpc": "2.0", "id": req.get("id", 1), "result": result}
        sys.stdout.write(json.dumps(resp) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
