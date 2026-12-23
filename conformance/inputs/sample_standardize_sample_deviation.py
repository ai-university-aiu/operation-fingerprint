import numpy as np


def standardize_sample(values):
    return (values - np.mean(values)) / np.std(values, ddof=1)
