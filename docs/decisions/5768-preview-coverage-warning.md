## #5768 - MCP document preview carries the stock coverage message

**Decided:** Forward the existing `not_judged` message from the document post gate to the MCP preview response. Include it in the successful response's warnings after the engine warning check. Keep the shared gate, engine refusal and NC output unchanged. Use no new dependency.

**Why:** At baseline `b3983cc50d5bfdc72d59c6e00ce53765b3325df2`, the gate supplies this message, but the preview context drops it. A client can receive NC text without knowing that stock simulation did not judge the complete program. The existing message gives the same coverage information as the normal post.

**Considered and dropped:** Changing the gate to block this message would change the existing post behavior. Adding the coverage message before the engine warning check would treat a nonblocking coverage message as an engine refusal. The fix carries the message separately until that check is complete.

**Cost to change later:** A different response field would require an MCP response change and updated tests. A change to whether incomplete coverage blocks posting needs a separate decision about the shared gate.
