//! DMC 7.0 Shipped Prior Dictionary (Size: exactly 2048 bytes).
//! Used exclusively for sub-1KB micro-file compression.

pub const SHIPPED_PRIOR_DICT: [u8; 2048] = {
    // 2048-byte deterministic static prior for text/code/markup/JSON/XML
    let text: &[u8] = b"{\"id\":0,\"name\":\"root\",\"type\":\"object\",\"version\":\"1.0.0\",\"data\":[],\"valid\":true,\"status\":200,\"message\":\"ok\",\"count\":0}\n\
<root xmlns=\"http://www.w3.org/2000/xmlns/\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" version=\"1.0\"><element name=\"item\" type=\"xs:string\"/><data></data></root>\n\
<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"UTF-8\"><title>Document</title><link rel=\"stylesheet\" href=\"style.css\"></head><body><div class=\"container\" id=\"app\"></div></body></html>\n\
function main(argc: number, argv: string[]): Result<void, Error> { const self = this; let count = 0; if (count === 0) { return Ok(); } else { return Err(new Error(\"failed\")); } }\n\
pub fn process_event(event: &Event) -> Result<(), Box<dyn std::error::Error>> { match event { Event::Start => Ok(()), Event::Stop => Ok(()), _ => Err(\"unknown\".into()) } }\n\
#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\nint main(int argc, char** argv) { if (argc < 2) return 1; printf(\"%s\\n\", argv[1]); return 0; }\n\
import os\nimport sys\nimport json\ndef handle_request(req, context):\n    payload = json.loads(req.get('body', '{}'))\n    return {'statusCode': 200, 'body': json.dumps({'result': 'success'})}\n\
the of and to in a is that for it as was with on as by he at from or this an but his not they are which you were their one all also how we our out many then them these so some her would make like him into time has look two more write see no way could people my than first water been call who oil its now find long down day did get come made may part\n\
0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20\n\
true,false,null,undefined,NaN,Infinity,-Infinity\n\
SELECT id, name, created_at, updated_at, status FROM users WHERE status = 'active' ORDER BY id DESC LIMIT 100;\n\
2026-11-07T12:00:00.000Z [INFO] Service started on port 8080. Health check passed.\n\
";
    let mut buf = [0u8; 2048];
    let mut i = 0;
    while i < 2048 {
        buf[i] = text[i % text.len()];
        i += 1;
    }
    buf[0] = b'{';
    buf[2047] = b'\n';
    buf
};
