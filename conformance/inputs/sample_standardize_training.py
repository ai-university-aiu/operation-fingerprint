import numpy as np
from sklearn.preprocessing import StandardScaler


def standardize_training(features):
    """Scale each column with the scikit-learn StandardScaler."""
    scaler = StandardScaler(with_mean=True, with_std=True)
    return scaler.fit_transform(features)
