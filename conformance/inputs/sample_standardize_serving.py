import tensorflow_transform as tft


def standardize_serving(raw_column):
    # Scale the column with the tf.transform call.
    scaled = tft.scale_to_z_score(raw_column)
    return scaled
