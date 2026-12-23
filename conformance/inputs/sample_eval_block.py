def build_step(expression_text, values):
    operation = eval(expression_text)
    return operation(values)
