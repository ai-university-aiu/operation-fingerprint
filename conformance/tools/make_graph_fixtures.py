# Writes the small binary graph fixtures used by the conformance suite.
# It encodes protocol buffer messages by hand, so no TensorFlow or ONNX software is needed.
import struct, sys, os

def varint(number):
    out = bytearray()
    while True:
        low = number & 0x7F
        number >>= 7
        if number:
            out.append(low | 0x80)
        else:
            out.append(low)
            return bytes(out)

def key(field, wire):
    return varint((field << 3) | wire)

def text(field, value):
    raw = value.encode()
    return key(field, 2) + varint(len(raw)) + raw

def message(field, body):
    return key(field, 2) + varint(len(body)) + body

def integer(field, value):
    return key(field, 0) + varint(value)

def onnx_node(operation, attributes):
    body = text(4, operation) + text(1, "input_tensor") + text(2, "output_tensor")
    for name, value in attributes:
        attr = text(1, name) + (text(4, value) if isinstance(value, str) else integer(3, value))
        body += message(5, attr)
    return body

def tf_node(name, operation, attributes):
    body = text(1, name) + text(2, operation) + text(3, "input_tensor")
    for attr_name, value in attributes:
        if isinstance(value, bool):
            attr_value = integer(5, 1 if value else 0)
        elif isinstance(value, str):
            attr_value = text(2, value)
        else:
            attr_value = integer(3, value)
        body += message(5, text(1, attr_name) + message(2, attr_value))
    return body

def write(path, data):
    with open(path, "wb") as handle:
        handle.write(data)

here = os.path.dirname(os.path.abspath(__file__))
inputs = os.path.join(here, "..", "inputs")
graph = message(1, onnx_node("Constant", [])) + message(1, onnx_node("Resize", [("mode", "nearest"), ("coordinate_transformation_mode", "asymmetric")])) + message(1, onnx_node("Gather", []))
write(os.path.join(inputs, "sample_resize_nearest.onnx"), message(7, graph))
graph = message(1, onnx_node("Resize", [("mode", "linear")]))
write(os.path.join(inputs, "sample_resize_linear.onnx"), message(7, graph))
nodes = message(1, tf_node("scale", "Const", [])) + message(1, tf_node("resize", "ResizeNearestNeighbor", [("align_corners", False), ("half_pixel_centers", True), ("T", 1)])) + message(1, tf_node("lookup", "GatherV2", []))
write(os.path.join(inputs, "sample_resize_nearest.pb"), nodes)
nodes = message(1, tf_node("resize", "ResizeBilinear", [("align_corners", False), ("half_pixel_centers", True), ("T", 1)]))
write(os.path.join(inputs, "sample_resize_bilinear.pb"), nodes)
