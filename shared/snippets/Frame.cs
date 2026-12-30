public static class Frame
{
    #region Sampling
    public static int Clamp(int value)
    {
        return System.Math.Clamp(value, 1, 8);
    }
    #endregion
}
