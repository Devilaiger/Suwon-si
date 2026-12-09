"""Local IPC authentication and bounded, non-executable arithmetic."""
import ast
import hmac
import math
import operator
import grpc


class AuthInterceptor(grpc.aio.ServerInterceptor):
    def __init__(self, token):
        if len(token) < 43 or not token.isascii():
            raise ValueError("A private random GLOBAL_CHAT_SESSION_TOKEN is required")
        self.expected = ("Bearer " + token).encode("ascii")

    async def intercept_service(self, continuation, details):
        handler = await continuation(details)
        headers = [v for k, v in details.invocation_metadata if k == "authorization"]
        if len(headers) == 1 and hmac.compare_digest(headers[0].encode("utf-8"), self.expected):
            return handler

        async def deny(request, context):
            await context.abort(grpc.StatusCode.UNAUTHENTICATED, "Authentication required")

        async def deny_stream(request, context):
            await context.abort(grpc.StatusCode.UNAUTHENTICATED, "Authentication required")
            if False:
                yield None

        if handler is None:
            return None
        factory = {(False, False): grpc.unary_unary_rpc_method_handler,
                   (False, True): grpc.unary_stream_rpc_method_handler,
                   (True, False): grpc.stream_unary_rpc_method_handler,
                   (True, True): grpc.stream_stream_rpc_method_handler}
        return factory[handler.request_streaming, handler.response_streaming](
            deny_stream if handler.response_streaming else deny,
            request_deserializer=handler.request_deserializer,
            response_serializer=handler.response_serializer)


def calculate(expression):
    if not isinstance(expression, str) or not 0 < len(expression) <= 256:
        raise ValueError("Expression must contain 1–256 characters")
    tree = ast.parse(expression, mode="eval")
    if sum(1 for _ in ast.walk(tree)) > 64:
        raise ValueError("Expression is too complex")
    binary = {ast.Add: operator.add, ast.Sub: operator.sub, ast.Mult: operator.mul,
              ast.Div: operator.truediv, ast.FloorDiv: operator.floordiv, ast.Mod: operator.mod}

    def visit(node, depth=0):
        if depth > 12:
            raise ValueError("Expression is too deeply nested")
        if isinstance(node, ast.Constant) and type(node.value) in (int, float):
            value = node.value
        elif isinstance(node, ast.BinOp) and type(node.op) in binary:
            value = binary[type(node.op)](visit(node.left, depth + 1), visit(node.right, depth + 1))
        elif isinstance(node, ast.UnaryOp) and isinstance(node.op, (ast.UAdd, ast.USub)):
            value = visit(node.operand, depth + 1) * (-1 if isinstance(node.op, ast.USub) else 1)
        else:
            raise ValueError("Only bounded arithmetic is supported")
        if abs(value) > 1e15 or not math.isfinite(value):
            raise ValueError("Arithmetic result exceeds limit")
        return value
    return visit(tree.body)
